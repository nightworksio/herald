use std::borrow::Cow;
use std::collections::BTreeMap;
use std::future::Future;
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex, PoisonError};

use herald_config::{ConfiguredStore, GithubApp};
use herald_core::Attempts;
use herald_flows::{Connected, MINTED_AHEAD, unserved, variables_token};
use herald_kinds::{KvAt, Local, Opened, Opening, SqlAt};
use herald_ports::{
    Base, Boxed, Clock, DynHttp, DynKv, DynSecrets, DynSql, DynStore, Erased, Heard, Http, Keyring,
    Outbound, Owned, RecordOptions, Scrubber, Secret, SecretError, Secrets, Signer, Store,
};
use jiff::Timestamp;

use crate::counted::Counted;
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
/// it carries known to `scrubber`; the GitHub Apps a store may write as,
/// with each token minted for one while it is good.
pub struct Opener<H> {
    host: Arc<H>,
    outbound: Outbound,
    made: Arc<AtomicUsize>,
    secrets: Read<H>,
    heard: Heard,
    apps: BTreeMap<String, GithubApp>,
    minted: Mutex<BTreeMap<(String, String), (Secret, Timestamp)>>,
}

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
            apps: BTreeMap::new(),
            minted: Mutex::default(),
        }
    }

    /// The same, a store writing as one of `apps` (ADR-0118).
    #[must_use]
    pub fn minting(self, apps: BTreeMap<String, GithubApp>) -> Self {
        Self { apps, ..self }
    }

    /// The token minted for `app` and `repository`, where it is good at
    /// `now` for longer than [`MINTED_AHEAD`].
    fn held(&self, key: &(String, String), now: Timestamp) -> Option<Secret> {
        self.minted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .filter(|(_, expires)| now < *expires - MINTED_AHEAD)
            .map(|(token, _)| token.clone())
    }

    /// The same, each request its stores' connections send heard by
    /// `heard` (ADR-0089).
    #[must_use]
    pub fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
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
                .hearing(self.heard.clone()),
        )))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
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

    fn variables_token<'a>(
        &'a self,
        app: &'a str,
        repository: &'a str,
    ) -> Boxed<'a, Result<Secret, String>> {
        Box::pin(async move {
            let now = self.host.clock().now();
            let key = (app.to_owned(), repository.to_owned());
            if let Some(token) = self.held(&key, now) {
                return Ok(token);
            }
            let configured = self.apps.get(app).ok_or_else(|| {
                format!("no [github_apps.{app}] is given; name one the config gives")
            })?;
            let name = configured.private_key.secret.as_str();
            let private = self.secrets.secret(name).await.map_err(|_| {
                format!("{name} is not set; the GitHub App {app} signs the store's tokens with it")
            })?;
            let http = self.connect(&configured.api)?;
            let (token, expires) = variables_token(
                (app, configured, private),
                repository,
                (self.host.signer(), &http),
                now,
            )
            .await?;
            self.minted
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key, (token.clone(), expires));
            Ok(token)
        })
    }
}

/// The store `store` names, opened through `opening`, where it is one of
/// the kinds in `stores`, trying a write that lost a race `attempts` times
/// and each read and write of its records heard by `heard`.
///
/// # Errors
///
/// Where the store is not one of `stores`, or cannot be reached, saying why.
pub async fn reached<'o>(
    opening: Arc<dyn Opening + 'o>,
    store: &ConfiguredStore,
    (attempts, heard): (Attempts, &Heard),
    stores: &[&str],
) -> Result<OpenedRecords<'o>, String> {
    if !stores.contains(&store.kind()) {
        return Err(unserved(stores));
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
