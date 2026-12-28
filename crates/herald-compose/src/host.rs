use std::borrow::Cow;
use std::future::{Future, ready};
use std::sync::Arc;

use herald_kinds::{KvAt, SqlAt};
use herald_ports::{Base, Binding, Heard, Outbound, Unstreamed};
use lunarlight_clock::{Clock, DynTimer};
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_egress::Proxy;
use lunarlight_http::Http;
use lunarlight_llm::DynInfer;
use lunarlight_rand::Random;
use lunarlight_redact::Learned;
use lunarlight_secret::Secrets;
use lunarlight_socket::DynDialer;
use lunarlight_store::{
    Answer, Dialect, Kv, Pair, Sql, Stamped, Statement, StoreError, Versionstamp,
};

/// What a platform gives herald: its ports, its variables, and the
/// databases it offers.
pub trait Host: Send + Sync {
    /// What reaches one base URL, or every public address.
    type Http: Http + Clone + Send + 'static;
    /// Where secrets are read.
    type Secrets: Secrets + Send;
    /// The time.
    type Clock: Clock + Clone + Send + 'static;
    /// What signs, seals and draws random bytes.
    type Signer: Signer + Sealer + Random + Clone + Send + 'static;
    /// What verifies.
    type Verifier: Verifier + Send;
    /// A database the platform offers.
    type Sql: Sql + Send + 'static;
    /// A key-value store the platform offers.
    type Kv: Kv + Send + 'static;

    /// What reaches `base`, within `outbound`'s bounds, through its proxy
    /// and trusting its roots.
    ///
    /// # Errors
    ///
    /// Where `base` cannot be reached from here, or this host cannot go
    /// through `outbound`'s proxy or trust its roots, saying why.
    fn connect(&self, base: Base<'_>, outbound: &Outbound) -> Result<Self::Http, String>;

    /// The variable `name`, where the platform sets it and it is not empty.
    fn var(&self, name: &str) -> Option<Cow<'_, str>>;

    /// Where secrets are read.
    fn secrets(&self) -> &Self::Secrets;

    /// The time.
    fn clock(&self) -> &Self::Clock;

    /// What signs.
    fn signer(&self) -> &Self::Signer;

    /// What verifies.
    fn verifier(&self) -> &Self::Verifier;

    /// What opens outbound TCP connections within `outbound`'s bounds,
    /// trusting its roots, where it offers them (ADR-0094); a host that
    /// offers none refuses each.
    ///
    /// # Errors
    ///
    /// Where this host cannot trust `outbound`'s roots, saying why.
    fn streams(&self, _outbound: &Outbound) -> Result<Box<dyn DynDialer + Send>, String> {
        Ok(Box::new(Unstreamed))
    }

    /// The database at `at`.
    ///
    /// # Errors
    ///
    /// Where the platform offers no such database, or it cannot be opened,
    /// saying why.
    fn sql(&self, at: SqlAt<'_>) -> impl Future<Output = Result<Self::Sql, String>>;

    /// The key-value store at `at`.
    ///
    /// # Errors
    ///
    /// Where the platform offers no such store, or it cannot be opened,
    /// saying why.
    fn kv(&self, at: KvAt<'_>) -> impl Future<Output = Result<Self::Kv, String>>;

    /// A nonce no other run or job takes, which keeps each job's name for
    /// its leases its own (ADR-0005).
    fn nonce(&self) -> String;

    /// The scrubber everything it writes shares, where it keeps one beside
    /// herald's composition; herald composed on it keeps its own where it
    /// keeps none (ADR-0089).
    fn scrubber(&self) -> Option<Learned> {
        None
    }

    /// What hears what its runs do for the log's `debug` lines, where it
    /// keeps one beside herald's composition and hears each request its
    /// own connections send; herald composed on it hears them itself where
    /// it keeps none (ADR-0089).
    fn heard(&self) -> Option<Heard> {
        None
    }

    /// What hears an activity entry its runs could not keep, where it
    /// keeps one beside herald's composition, so its own output says so;
    /// herald composed on it keeps its own where it keeps none (ADR-0099).
    fn missed(&self) -> Option<herald_flows::Missed> {
        None
    }

    /// What waits between two sendings of a request herald sends again,
    /// where it offers one; herald sends no request again on a host that
    /// offers none (ADR-0125).
    fn timer(&self) -> Option<Arc<dyn DynTimer + Send + Sync>> {
        None
    }

    /// What pauses a run there, where herald has a timer on it: a merge
    /// queue's steps pause with it between reads of a head herald updated
    /// (ADR-0087), and take none where there is none.
    fn pauser(&self) -> Option<&dyn DynTimer> {
        None
    }

    /// The model it runs beside herald through `binding` (ADR-0059).
    ///
    /// # Errors
    ///
    /// Where it runs no model through such a binding, saying why.
    fn inference(&self, binding: Binding<'_>) -> Result<Arc<dyn DynInfer + Send>, String> {
        Err(unbound(binding))
    }
}

/// Why a host refuses a model it runs nothing through `binding` for.
#[must_use]
pub fn unbound(binding: Binding<'_>) -> String {
    format!("this host runs no model through {binding}; herald doctor names the hosts that do")
}

/// The database, or key-value store, of a host that offers none: every
/// statement and key is refused.
#[derive(Debug)]
pub struct Unoffered(());

/// Why a host refuses a database or key-value store it does not offer.
pub const UNOFFERED: &str =
    "this host offers no such store; herald doctor names the stores it keeps records in";

fn unreached<T: Send>() -> impl Future<Output = Result<T, StoreError>> + Send {
    ready(Err(StoreError::unavailable(UNOFFERED)))
}

impl Sql for Unoffered {
    /// SQLite's, though no statement is run in it.
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn transaction(
        &self,
        _: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        unreached()
    }
}

impl Kv for Unoffered {
    fn get(
        &self,
        _: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        unreached()
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        unreached()
    }

    fn delete_if(
        &self,
        _: &[String],
        _: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        unreached()
    }

    fn list(&self, _: &[String]) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        unreached()
    }
}

/// `outbound`, where `host` can keep it: refused where it names a proxy or
/// certificate authorities `host` cannot use. The proxy's URL is never
/// repeated, as it may hold its credentials.
///
/// # Errors
///
/// `outbound` names a proxy or roots, saying which and what to write.
pub fn plain(outbound: &Outbound, host: &str) -> Result<(), String> {
    if matches!(outbound.proxy, Proxy::At(_)) {
        return Err(format!(
            "{host} cannot send herald's requests through the proxy [http] proxy names; set it to \"environment\" or \"none\""
        ));
    }
    if let Some(roots) = &outbound.roots {
        return Err(format!(
            "{host} cannot trust the certificate authorities in {}; remove [http] ca_file",
            roots.origin
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::SecretText;

    use super::*;

    #[test]
    fn a_proxy_or_roots_a_host_cannot_use_are_refused_without_the_proxy_s_url() {
        assert_eq!(plain(&Outbound::default(), "this host"), Ok(()));
        let proxied = Outbound {
            proxy: Proxy::At(SecretText::plain("https://user:secret@proxy.example")),
            ..Outbound::default()
        };
        let refused = plain(&proxied, "this host").unwrap_err();
        assert!(refused.starts_with("this host cannot send"), "{refused}");
        assert!(!refused.contains("secret"), "{refused}");
        let rooted = Outbound {
            roots: Some(lunarlight_egress::Roots {
                origin: "ca.pem".to_owned(),
                pem: String::new(),
            }),
            ..Outbound::default()
        };
        assert_eq!(
            plain(&rooted, "this host"),
            Err("this host cannot trust the certificate authorities in ca.pem; remove [http] ca_file".to_owned())
        );
        let unproxied = Outbound {
            proxy: Proxy::Direct,
            ..Outbound::default()
        };
        assert_eq!(plain(&unproxied, "this host"), Ok(()));
    }

    #[test]
    fn what_a_host_does_not_offer_refuses_everything() {
        let none = Unoffered(());
        let key = ["k".to_owned()];
        let stamp = Versionstamp("1".to_owned());
        let kv = StoreError::unavailable(UNOFFERED);
        let sql = pollster::block_on(none.transaction(Vec::new()));
        assert_eq!(sql, Err(kv.clone()));
        assert_eq!(none.dialect(), Dialect::Sqlite);
        assert_eq!(pollster::block_on(none.get(&key)), Err(kv.clone()));
        assert_eq!(
            pollster::block_on(none.set_if(&key, Vec::new(), None)),
            Err(kv.clone())
        );
        assert_eq!(
            pollster::block_on(none.delete_if(&key, stamp)),
            Err(kv.clone())
        );
        assert_eq!(pollster::block_on(none.list(&key)), Err(kv));
        assert!(format!("{none:?}").starts_with("Unoffered"));
    }
}
