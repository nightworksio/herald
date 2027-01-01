use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::{Future, ready};

use herald_compose::{
    EGRESS_GUARDED, Host, KvAt, Reached, Reaching, SqlAt, UNOFFERED, Unoffered, plain,
};
use herald_crypto::{RingSigner, RingVerifier, SystemRandom};
use herald_environment::{EnvSecrets, SystemClock};

use herald_ports::{Base, Outbound};
use lunarlight_clock::{DynTimer, Timer};
use lunarlight_egress::{Egress, NoResolver, Outward, Policy, Proxy};
use lunarlight_egress_wasi::WasiHttp as Outgoing;
use lunarlight_secret::{Secret, SecretError, Secrets};
use send_wrapper::SendWrapper;

/// The component's `Http`: `wasi:http` through Lunarlight's Spin egress,
/// sending only what one connection may reach.
pub(super) type WasiHttp = Reached<Egress<Outgoing, NoResolver>>;

/// Waiting, with the component's own monotonic clock.
pub(super) struct WasiTimer;

impl Timer for WasiTimer {
    fn sleep(&self, duration: std::time::Duration) -> impl Future<Output = ()> + Send {
        SendWrapper::new(async move {
            wstd::task::sleep(duration.into()).await;
        })
    }
}

/// Where a host holds variables beside its environment: the value it holds
/// by a name, `None` where it holds none, or why it could not be read.
pub(super) type Variables = fn(&str) -> Result<Option<String>, String>;

/// What a host holds beside its environment: its variables, and where a
/// secret too long for one of them is kept in pieces.
#[derive(Clone, Copy)]
pub(super) struct Held {
    /// Its variables, where it holds any.
    pub(super) variables: Option<Variables>,
    /// Each secret its variables do not hold, joined from its pieces,
    /// where it keeps any.
    pub(super) pieces: Option<Variables>,
}

/// What the host the component is built for holds beside its environment:
/// Spin's application variables, and the pieces in its key-value store
/// `default`, in a build with the `spin` or `spin-postgres` feature, and
/// nothing in another.
#[cfg(feature = "spin-postgres")]
pub(super) const HELD: Held = Held {
    variables: Some(super::spin::variable),
    pieces: Some(super::spin::pieces),
};
#[cfg(not(feature = "spin-postgres"))]
pub(super) const HELD: Held = Held {
    variables: None,
    pieces: None,
};

/// The variable `name` `variables` hold, where there are any.
fn held(variables: Option<Variables>, name: &str) -> Result<Option<String>, String> {
    variables.map_or(Ok(None), |variables| variables(name))
}

/// Secrets read from the host's variables, then from the pieces it keeps,
/// and from its environment and the files the environment names where
/// neither holds one by the name (ADR-0007, ADR-0017).
pub(super) struct WasiSecrets {
    held: Held,
    environment: EnvSecrets,
}

impl Secrets for WasiSecrets {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        let holding = match held(self.held.variables, name) {
            Ok(Some(value)) if !value.is_empty() => Ok(Some(value)),
            Ok(_) => held(self.held.pieces, name),
            Err(reason) => Err(reason),
        };
        let name = name.to_owned();
        async move {
            match holding {
                Ok(Some(value)) if !value.is_empty() => Ok(Secret::named(name, value)),
                Ok(_) => self.environment.get(&name).await,
                Err(reason) => Err(SecretError::Unavailable { name, reason }),
            }
        }
    }
}

/// A `wasi:http` host: its variables and environment, and what reaches out
/// through it.
pub(super) struct WasiHost {
    vars: BTreeMap<String, String>,
    variables: Option<Variables>,
    secrets: WasiSecrets,
    signer: RingSigner,
    verifier: RingVerifier,
}

impl WasiHost {
    /// The host whose environment is `vars`, as `(name, value)`, holding
    /// what `held` names beside it.
    pub(super) fn new(vars: impl IntoIterator<Item = (String, String)>, held: Held) -> Self {
        let vars: BTreeMap<String, String> = vars.into_iter().collect();
        Self {
            secrets: WasiSecrets {
                held,
                environment: EnvSecrets::from_vars(vars.clone()),
            },
            signer: RingSigner::new(SystemRandom),
            verifier: RingVerifier::verifying(),
            variables: held.variables,
            vars,
        }
    }
}

/// The variable naming Spin's SQLite database where `default` is not the one.
#[cfg(feature = "spin")]
const SPIN_DATABASE: &str = "HERALD_SPIN_DATABASE";

#[cfg(feature = "spin-postgres")]
type Database = super::spin::SpinSql;
#[cfg(not(feature = "spin-postgres"))]
type Database = Unoffered;

/// `policy` as a component's connection holds it: opened within the whole
/// of its total, and sent direct.
pub(super) fn direct(policy: Policy) -> Policy {
    Policy {
        connect: policy.total.unwrap_or(policy.idle),
        proxy: Proxy::Direct,
        ..policy
    }
}

impl Host for WasiHost {
    type Http = WasiHttp;
    type Secrets = WasiSecrets;
    type Clock = SystemClock;
    type Signer = RingSigner;
    type Verifier = RingVerifier;
    type Sql = Database;
    type Kv = Unoffered;

    fn connect(&self, base: Base<'_>, outbound: &Outbound) -> Result<WasiHttp, String> {
        plain(outbound, "a WASI component")?;
        let reaching = Reaching::unresolved(base, self.var(EGRESS_GUARDED).as_deref())?;
        let policy = direct(reaching.policy(outbound, Outward::NamesUnchecked));
        lunarlight_egress_wasi::client(policy)
            .map(|client| Reached::new(client, reaching))
            .map_err(|unkept| unkept.to_string())
    }

    fn pauser(&self) -> Option<&dyn DynTimer> {
        Some(&WasiTimer)
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        match held(self.variables, name) {
            Ok(Some(value)) if !value.is_empty() => Some(Cow::Owned(value)),
            _ => self
                .vars
                .get(name)
                .filter(|value| !value.is_empty())
                .map(|value| Cow::Borrowed(value.as_str())),
        }
    }

    fn secrets(&self) -> &WasiSecrets {
        &self.secrets
    }

    fn clock(&self) -> &SystemClock {
        &SystemClock
    }

    fn nonce(&self) -> String {
        herald_environment::nonce()
    }

    fn signer(&self) -> &RingSigner {
        &self.signer
    }

    fn verifier(&self) -> &RingVerifier {
        &self.verifier
    }

    #[cfg(feature = "spin-postgres")]
    fn sql(&self, at: SqlAt<'_>) -> impl Future<Output = Result<Database, String>> {
        ready(match at {
            #[cfg(feature = "spin")]
            SqlAt::Sqlite { busy, .. } => Ok(Database::sqlite(
                self.var(SPIN_DATABASE)
                    .map_or_else(|| "default".to_owned(), Cow::into_owned),
                busy,
            )),
            SqlAt::Postgres {
                url,
                connect,
                statement,
                ..
            } => lunarlight_store_spin::SpinPostgres::new(url)
                .within(connect.unsigned_abs(), statement.unsigned_abs())
                .map(Database::postgres)
                .map_err(|refused| refused.to_string()),
            #[cfg(not(feature = "spin"))]
            SqlAt::Sqlite { .. } | SqlAt::D1(_) | SqlAt::DurableObject { .. } => {
                Err(UNOFFERED.to_owned())
            }
            #[cfg(feature = "spin")]
            SqlAt::D1(_) | SqlAt::DurableObject { .. } => Err(UNOFFERED.to_owned()),
        })
    }

    #[cfg(not(feature = "spin-postgres"))]
    fn sql(&self, _: SqlAt<'_>) -> impl Future<Output = Result<Database, String>> {
        ready(Err(UNOFFERED.to_owned()))
    }

    fn kv(&self, _: KvAt<'_>) -> impl Future<Output = Result<Unoffered, String>> {
        ready(Err(UNOFFERED.to_owned()))
    }

    #[cfg(feature = "spin")]
    fn inference(
        &self,
        binding: herald_ports::Binding<'_>,
    ) -> Result<std::sync::Arc<dyn lunarlight_llm::DynInfer + Send>, String> {
        match binding {
            herald_ports::Binding::SpinLlm => {
                Ok(std::sync::Arc::new(lunarlight_llm_spin::SpinLlm::new()))
            }
            herald_ports::Binding::WorkersAi(_) => Err(herald_compose::unbound(binding)),
        }
    }
}
