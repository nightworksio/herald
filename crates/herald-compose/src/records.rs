use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use herald_config::ConfiguredStore;
use herald_core::Attempts;
use herald_flows::{Connected, unserved};
use herald_kinds::{KvAt, Local, Opened, Opening, SqlAt};
use herald_ports::{
    Base, Clock, DynHttp, DynKv, DynSecrets, DynSql, DynStore, Erased, Heard, Http, Keyring,
    Outbound, Owned, RecordOptions, Scrubber, Secret, SecretError, Secrets, Signer, Store,
};

use crate::counted::{Counted, Deadlines, Retrying};
use crate::host::Host;

pub use herald_kinds::{GITHUB_REPOSITORY, GITHUB_TOKEN};

/// Where a run keeps its records, as the config names it, opened.
pub struct OpenedRecords<'o>(Opened<'o>);

impl<'o> OpenedRecords<'o> {
    /// The records `opened` keeps.
    #[must_use]
    pub const fn new(opened: Opened<'o>) -> Self {
        Self(opened)
    }

    /// Whether it reads the routes' own posts rather than keeping records.
    #[must_use]
    pub const fn reads_posts(&self) -> bool {
        matches!(self.0, Opened::Posts)
    }

    /// `work` done over the store, or over the routes' posts, signed by
    /// `signer`, where they keep the records.
    pub async fn serve<W: Served, H: Http + Clone, G: Signer + Clone>(
        &self,
        connected: &Connected<H>,
        signer: &G,
        work: W,
    ) -> W::Done {
        match &self.0 {
            Opened::Kept(store) => work.over(&Erased(&**store as &dyn DynStore)).await,
            Opened::Posts => work.over(&connected.marked(signer.clone())).await,
        }
    }
}

/// Work done over whichever store the config names.
pub trait Served {
    /// What the work did.
    type Done;

    /// The work done over `store`.
    fn over<S: Store + Keyring>(self, store: &S) -> impl Future<Output = Self::Done>;
}

/// A host, as the stores it opens see it: its connections bound by
/// `outbound`, each request they send counted on `made` and each secret
/// it carries known to `scrubber`.
pub struct Opener<H> {
    host: Arc<H>,
    outbound: Outbound,
    made: Arc<AtomicUsize>,
    secrets: Read<H>,
    heard: Heard,
    deadlines: Option<Deadlines>,
    front: Option<Front>,
}

/// Where the database a Worker keeps records in is reached from elsewhere:
/// the Worker's store endpoint, and the secret holding the store token
/// presented there (ADR-0119).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Front {
    url: String,
    token: String,
}

/// Why the CLI presents the token at a Worker's store endpoint.
const PRESENTED: &str = "the CLI presents it at the Worker's store endpoint";

/// A host's secrets, each one read known to `scrubber`.
struct Read<H> {
    host: Arc<H>,
    scrubber: Scrubber,
}

impl<H: Host + Send> Secrets for Read<H> {
    fn secret(&self, name: &str) -> impl Future<Output = Result<Secret, SecretError>> + Send {
        let read = self.host.secrets().secret(name);
        let scrubber = self.scrubber.clone();
        async move {
            let secret = read.await?;
            scrubber.keep(&secret);
            Ok(secret)
        }
    }
}

impl<H: Host> Opener<H> {
    /// `host`, opening stores whose connections keep within `outbound`,
    /// count each request on `made` and make each secret it carries known
    /// to `scrubber`.
    #[must_use]
    pub fn new(
        host: Arc<H>,
        outbound: Outbound,
        made: Arc<AtomicUsize>,
        scrubber: Scrubber,
    ) -> Self {
        Self {
            secrets: Read {
                host: Arc::clone(&host),
                scrubber,
            },
            host,
            outbound,
            made,
            heard: Heard::DEAF,
            deadlines: None,
            front: None,
        }
    }

    /// The same, reaching a database a Worker keeps through the Worker's
    /// store endpoint under `url`, `[server] url`, with the store token in
    /// the secret `token` (ADR-0119).
    #[must_use]
    pub fn fronted(self, url: &str, token: &str) -> Self {
        Self {
            front: Some(Front {
                url: format!("{}{}", url.trim_end_matches('/'), herald_records::STORE),
                token: token.to_owned(),
            }),
            ..self
        }
    }

    /// The same, each request its stores' connections send heard by
    /// `heard` (ADR-0089).
    #[must_use]
    pub fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
    }

    /// The same, its stores' connections taking no wait to send a request
    /// again that ends at or past when a run under way is stopped
    /// (ADR-0125).
    #[must_use]
    pub(crate) fn bounded(self, deadlines: Deadlines) -> Self {
        Self {
            deadlines: Some(deadlines),
            ..self
        }
    }
}

impl<H> Opening for Opener<H>
where
    H: Host + Send,
    H::Http: Send + 'static,
    H::Clock: Send + 'static,
    H::Sql: 'static,
    H::Kv: 'static,
{
    fn connect(&self, base: &str) -> Result<Owned<dyn DynHttp + Send>, String> {
        let http = self.host.connect(Base::At(base), &self.outbound)?;
        Ok(Owned::new(Box::new(
            Counted::scrubbed(http, Arc::clone(&self.made), self.secrets.scrubber.clone())
                .hearing(self.heard.clone())
                .retrying(Retrying::of(&*self.host, &self.outbound).within(self.deadlines.clone())),
        )))
    }

    fn var(&self, name: &str) -> Option<&str> {
        self.host.var(name)
    }

    fn secrets(&self) -> &dyn DynSecrets {
        &self.secrets
    }

    fn clock(&self) -> Owned<dyn Clock> {
        Owned::new(Box::new(self.host.clock().clone()))
    }

    fn nonce(&self) -> String {
        self.host.nonce()
    }

    fn sql<'a>(&'a self, at: SqlAt<'a>) -> Local<'a, Result<Owned<dyn DynSql>, String>> {
        Box::pin(async move {
            if let (Some(front), SqlAt::D1(_) | SqlAt::DurableObject { .. }) = (&self.front, at) {
                let http = self.connect(&front.url)?;
                let token = self.secret(&front.token, PRESENTED).await?;
                let behind = herald_records::Behind::new(http, front.url.clone(), token);
                return Ok(Owned::new(Box::new(behind) as Box<dyn DynSql>));
            }
            let sql = self.host.sql(at).await?;
            Ok(Owned::new(Box::new(sql) as Box<dyn DynSql>))
        })
    }

    fn kv<'a>(&'a self, at: KvAt<'a>) -> Local<'a, Result<Owned<dyn DynKv>, String>> {
        Box::pin(async move {
            let kv = self.host.kv(at).await?;
            Ok(Owned::new(Box::new(kv) as Box<dyn DynKv>))
        })
    }
}

/// The store `store`, written at `at`, names, opened through `opening`,
/// where it is one of the kinds in `stores`, trying a write that lost a
/// race or met an unreachable store `attempts` times and each read and
/// write of its records heard by `heard`.
///
/// # Errors
///
/// Where the store is not one of `stores`, or cannot be reached, saying why.
pub async fn reached<'o>(
    opening: Arc<dyn Opening + 'o>,
    (store, at): (&ConfiguredStore, &str),
    (attempts, heard): (Attempts, &Heard),
    stores: &[&str],
) -> Result<OpenedRecords<'o>, String> {
    if !stores.contains(&store.kind()) {
        return Err(unserved(stores, at));
    }
    let seal = match store.key() {
        Some(key) => Some(
            opening
                .secret(&key.secret, "the store seals its records with it")
                .await?,
        ),
        None => None,
    };
    heard.keeping(store.kind());
    let options = RecordOptions {
        seal,
        attempts,
        heard: heard.clone(),
    };
    store.open(opening, options).await.map(OpenedRecords::new)
}
