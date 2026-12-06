//! The native binary as the host herald is composed on, its stores reached
//! over the run's connections (ADR-0005, ADR-0017).

use std::collections::BTreeMap;
use std::future::{Future, ready};

use herald_compose::{Composed, Host, Hosting, KvAt, SqlAt, UNOFFERED, Unoffered};
use herald_config::{Config, Uses};
use herald_crypto::{RingSigner, RingVerifier};
use herald_environment::{EnvSecrets, SystemClock};
use herald_native::{NativePostgres, NativeSql, NativeSqlite, NativeStreams, Timeouts};
use herald_ports::{Base, Outbound, Streams};

use super::{Connect, Connection};

/// The native binary, as the host its stores are reached through.
pub(crate) struct Native<'a> {
    vars: &'a BTreeMap<String, String>,
    secrets: EnvSecrets,
    signer: RingSigner,
    connect: Connect<'a>,
}

impl<'a> Native<'a> {
    pub(crate) fn new(vars: &'a BTreeMap<String, String>, connect: Connect<'a>) -> Self {
        Self {
            vars,
            secrets: EnvSecrets::from_vars(vars.clone()),
            signer: RingSigner::default(),
            connect,
        }
    }
}

impl Host for Native<'_> {
    fn scrubber(&self) -> Option<herald_ports::Scrubber> {
        self.connect.scrubber()
    }

    fn heard(&self) -> Option<herald_ports::Heard> {
        Some(self.connect.heard())
    }

    fn missed(&self) -> Option<herald_flows::Missed> {
        self.connect.missed()
    }

    fn timer(&self) -> Option<std::sync::Arc<dyn herald_ports::DynTimer + Send + Sync>> {
        self.connect
            .is_paced()
            .then(|| std::sync::Arc::new(herald_native::TokioTimer) as _)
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

    fn streams(&self, outbound: &Outbound) -> Result<Box<dyn Streams + Send>, String> {
        Ok(Box::new(NativeStreams::new(outbound)?))
    }

    fn var(&self, name: &str) -> Option<&str> {
        self.vars
            .get(name)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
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
        &RingVerifier
    }

    async fn sql(&self, at: SqlAt<'_>) -> Result<NativeSql, String> {
        match at {
            SqlAt::Sqlite { file, busy } => NativeSqlite::open(file, busy).map(NativeSql::Sqlite),
            SqlAt::Postgres {
                url,
                connect,
                statement,
            } => NativePostgres::connect(url, Timeouts { connect, statement })
                .await
                .map(|sql| NativeSql::Postgres(Box::new(sql))),
            SqlAt::D1(_) | SqlAt::DurableObject { .. } => return Err(UNOFFERED.to_owned()),
        }
        .map_err(|error| error.to_string())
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
) -> Result<Composed<'a, Native<'a>>, String> {
    Composed::new(
        Native::new(vars, connect),
        config.clone(),
        hosting,
        uses,
        run,
    )
    .await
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
}
