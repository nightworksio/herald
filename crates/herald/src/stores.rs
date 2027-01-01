//! The native binary as the host herald is composed on, its stores reached
//! over the run's connections (ADR-0005, ADR-0017), and the token a
//! Worker's store endpoint takes (ADR-0119).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::io::Write;

use herald_compose::{Composed, Host, Hosting, KvAt, SqlAt, UNOFFERED, Unoffered};
use herald_config::{Config, Uses};
use herald_core::{Lines, digest};
use herald_crypto::{RingSigner, RingVerifier, SystemRandom};
use herald_environment::{EnvSecrets, SystemClock};
use herald_native::{NativeSql, NativeStreams, Timeouts};
use herald_ports::{Base, Outbound};
use lunarlight_socket::DynDialer;

use super::output::say;
use super::{Connect, Connection, DONE, STOPPED};

/// The native binary, as the host its stores are reached through.
pub(crate) struct Native<'a> {
    vars: &'a BTreeMap<String, String>,
    secrets: EnvSecrets,
    signer: RingSigner,
    verifier: RingVerifier,
    connect: Connect<'a>,
}

impl<'a> Native<'a> {
    pub(crate) fn new(vars: &'a BTreeMap<String, String>, connect: Connect<'a>) -> Self {
        Self {
            vars,
            secrets: EnvSecrets::from_vars(vars.clone()),
            signer: RingSigner::new(SystemRandom),
            verifier: RingVerifier::verifying(),
            connect,
        }
    }

    /// The native binary, holding the secrets a secret store gave as `held`
    /// besides those its environment names (ADR-0135).
    pub(crate) fn holding(self, held: BTreeMap<String, String>) -> Self {
        Self {
            secrets: self.secrets.holding(held),
            ..self
        }
    }
}

impl Host for Native<'_> {
    fn scrubber(&self) -> Option<lunarlight_redact::Learned> {
        self.connect.scrubber()
    }

    fn heard(&self) -> Option<herald_ports::Heard> {
        Some(self.connect.heard())
    }

    fn missed(&self) -> Option<herald_flows::Missed> {
        self.connect.missed()
    }

    fn timer(&self) -> Option<std::sync::Arc<dyn lunarlight_clock::DynTimer + Send + Sync>> {
        self.connect
            .is_paced()
            .then(|| std::sync::Arc::new(herald_native::TokioTimer) as _)
    }

    fn pauser(&self) -> Option<&dyn lunarlight_clock::DynTimer> {
        Some(&herald_native::TokioTimer)
    }

    type Http = Connection;
    type Secrets = EnvSecrets;
    type Clock = SystemClock;
    type Signer = RingSigner;
    type Verifier = RingVerifier;
    type Sql = NativeSql;
    type Kv = Unoffered;

    fn connect(&self, base: Base<'_>, outbound: &Outbound) -> Result<Connection, String> {
        self.connect.reach_within(base, outbound)
    }

    fn streams(&self, outbound: &Outbound) -> Result<Box<dyn DynDialer + Send>, String> {
        Ok(Box::new(NativeStreams::new(outbound)?))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        crate::var(self.vars, name).map(Cow::Borrowed)
    }

    fn secrets(&self) -> &EnvSecrets {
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

    async fn sql(&self, at: SqlAt<'_>) -> Result<NativeSql, String> {
        match at {
            SqlAt::Sqlite { file, busy } => NativeSql::sqlite(file, busy),
            SqlAt::Postgres {
                url,
                connect,
                statement,
                answer,
            } => {
                let timeouts = Timeouts {
                    connect,
                    statement,
                    answer,
                };
                NativeSql::postgres(url, timeouts).await
            }
            SqlAt::D1(_) | SqlAt::DurableObject { .. } => return Err(UNOFFERED.to_owned()),
        }
        .map_err(|error| herald_ports::mended(&error))
    }

    fn kv(&self, _: KvAt<'_>) -> impl Future<Output = Result<Unoffered, String>> {
        ready(Err(UNOFFERED.to_owned()))
    }
}

/// herald composed on the native binary as `hosting` describes it, reading
/// the secrets a run that `uses` the config reads, and taking leases under
/// the run name `run`.
pub(crate) async fn composed<'a>(
    config: &Config,
    vars: &'a BTreeMap<String, String>,
    connect: Connect<'a>,
    hosting: Hosting,
    uses: Uses,
    run: impl Into<String>,
) -> Result<Composed<'a, Native<'a>>, Lines> {
    Composed::new(
        Native::new(vars, connect),
        config.clone(),
        hosting,
        uses,
        run,
    )
    .await
}

/// A new token for a Worker's store endpoint, `token`, printed to `out`
/// once with the hash herald.toml keeps; said on `err` where the system's
/// random generator made none (ADR-0119).
pub(crate) fn token(token: Option<String>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let Some(token) = token else {
        say(
            err,
            "the system's random generator failed, so no token was made",
        );
        return STOPPED;
    };
    say(out, &format!("The store's token: {token}"));
    say(
        out,
        "Set it as HERALD_STORE_TOKEN where the CLI runs, or in the secret [store] token names, and keep its hash in herald.toml under [store]:",
    );
    say(out, &format!("tokens = [\"sha256:{}\"]", digest(&token)));
    say(
        out,
        "Whoever holds it reads and writes every record the Worker's store keeps, at its /store. herald prints it only this once, and keeps nothing but its hash.",
    );
    DONE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::{Connector, NATIVE, native, waiting};

    #[test]
    fn a_native_host_waits_between_sendings_only_on_paced_connections() {
        let vars = BTreeMap::new();
        assert!(Native::new(&vars, &NATIVE).timer().is_some());
        let unpaced = Connector::new(&native, &waiting);
        assert!(Native::new(&vars, &unpaced).timer().is_none());
    }

    #[test]
    fn a_native_host_hears_an_entry_not_kept_as_its_connections_do() {
        let vars = BTreeMap::new();
        let unheard = Connector::new(&native, &waiting);
        assert!(Native::new(&vars, &unheard).missed().is_none());
        let missed = herald_flows::Missed::default();
        missed.missed("the store is full".to_owned());
        let hearing = Connector::new(&native, &waiting).missing(missed);
        let heard = Native::new(&vars, &hearing).missed().unwrap();
        assert_eq!(heard.taken().as_deref(), Some("the store is full"));
    }
}
