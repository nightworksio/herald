use std::borrow::Cow;
use std::future::{Future, ready};

use fastly::{ConfigStore, SecretStore};
use herald_compose::{EGRESS_GUARDED, Host, KvAt, Reaching, SqlAt, UNOFFERED, Unoffered, plain};
use herald_crypto::{RingSigner, RingVerifier, SystemRandom};
use herald_environment::SystemClock;
use herald_ports::{Base, Outbound};
use lunarlight_secret::{Secret, SecretError, Secrets};

use super::http::FastlyHttp;
use super::kv::{FastlyKv, opened};

/// The name of the Config Store and of the Secret Store herald reads.
pub(super) const STORE: &str = "herald";

/// Secrets from the Secret Store `herald`.
#[derive(Debug, Default)]
pub(super) struct StoreSecrets;

impl Secrets for StoreSecrets {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        let found = SecretStore::open(STORE)
            .ok()
            .and_then(|store| store.try_get(name).ok().flatten())
            .and_then(|secret| String::from_utf8(secret.plaintext().to_vec()).ok())
            .filter(|value| !value.is_empty())
            .map(|value| Secret::named(name, value))
            .ok_or_else(|| SecretError::Missing {
                name: name.to_owned(),
            });
        ready(found)
    }
}

/// A Compute service: its stores, and what reaches out through it. A
/// Compute service has no environment of its own, so each variable herald
/// reads is the Config Store's item of that name.
pub(super) struct FastlyHost {
    pub(super) config: Option<ConfigStore>,
    pub(super) secrets: StoreSecrets,
    pub(super) signer: RingSigner,
    pub(super) verifier: RingVerifier,
}

impl FastlyHost {
    pub(super) fn new() -> Self {
        Self {
            config: ConfigStore::try_open(STORE).ok(),
            secrets: StoreSecrets,
            signer: RingSigner::new(SystemRandom),
            verifier: RingVerifier::verifying(),
        }
    }

    /// The Config Store's item `name`.
    pub(super) fn item(&self, name: &str) -> Option<String> {
        self.config.as_ref()?.try_get(name).ok().flatten()
    }
}

impl Host for FastlyHost {
    type Http = FastlyHttp;
    type Secrets = StoreSecrets;
    type Clock = SystemClock;
    type Signer = RingSigner;
    type Verifier = RingVerifier;
    type Sql = Unoffered;
    type Kv = FastlyKv;

    fn connect(&self, base: Base<'_>, outbound: &Outbound) -> Result<FastlyHttp, String> {
        plain(outbound, "Fastly Compute")?;
        Reaching::unresolved(base, self.var(EGRESS_GUARDED).as_deref())
            .map(|reaching| FastlyHttp::new(reaching, outbound))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        self.item(name)
            .filter(|value| !value.is_empty())
            .map(Cow::Owned)
    }

    fn secrets(&self) -> &StoreSecrets {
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

    fn sql(&self, _: SqlAt<'_>) -> impl Future<Output = Result<Unoffered, String>> {
        ready(Err(UNOFFERED.to_owned()))
    }

    fn kv(&self, at: KvAt<'_>) -> impl Future<Output = Result<FastlyKv, String>> {
        ready(match at {
            KvAt::FastlyKv { store, tombstone } => opened(store, tombstone),
            KvAt::DenoKv(_) => Err(UNOFFERED.to_owned()),
        })
    }
}
