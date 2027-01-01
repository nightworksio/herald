use std::sync::Arc;

use herald_ports::{RecordOptions, StoreError};
use lunarlight_forge::{Api, Change, Forge, Limits, MOST_PAGE, Repository};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_store::FailedKind;
use lunarlight_store_forge::{BranchKv, NoBranch};

use crate::kv;
use crate::record_store::RecordStore;
use crate::records::{Blob, RecordBackend, Wrote};
use crate::seal::Seal;

mod moving;
mod old;

/// The branch the records are kept on where the store names none.
const BRANCH: &str = "herald-state";

/// The message of the commit that makes the branch.
const MADE: &str = "herald: the state branch";

/// The message of each commit that moves records from where an earlier
/// herald kept them.
const MOVED: &str = "herald: the records rewritten";

/// What the branch's first commit says of it.
const README: &str = "herald keeps its records on this branch, one directory per record.\n";

/// The store a [`Branch`] keeps.
pub type BranchStore<H, R> = RecordStore<BranchRecords<H, R>>;

/// A branch of a repository on GitHub, GitLab or Forgejo that records are
/// kept on (ADR-0156).
#[derive(Debug, Clone)]
pub struct Branch {
    repository: Repository,
    name: String,
}

impl Branch {
    /// The most entries a directory of the branch may hold and still be
    /// listed: as many as GitHub's Git Trees API answers of a recursive
    /// tree.
    pub const MOST_LISTED: usize = 100_000;

    /// The branch `name` of `repository`, or `herald-state`, reached at
    /// `api`.
    ///
    /// # Errors
    ///
    /// Where `repository` is no path the forge names a repository by.
    pub fn new(
        api: Api,
        repository: &str,
        name: Option<&str>,
    ) -> Result<Self, lunarlight_forge::Error> {
        let limits = Limits::new()
            .page(MOST_PAGE)
            .items(Self::MOST_LISTED)
            .pages(Self::MOST_LISTED / MOST_PAGE);
        Ok(Self {
            repository: api.limits(limits).repository(repository)?,
            name: name.unwrap_or(BRANCH).to_owned(),
        })
    }

    /// The store kept on the branch, reached through `http`, each write
    /// stamped by `random`, keeping its records as `options` say. Records an
    /// earlier herald kept on it are rewritten first.
    ///
    /// # Errors
    ///
    /// Where the branch's name is none git takes, the forge does not answer
    /// what is on the branch, or a record an earlier herald kept there could
    /// not be rewritten.
    pub async fn opened<H: Http + Send, R: Random>(
        self,
        http: H,
        random: R,
        options: RecordOptions,
    ) -> Result<BranchStore<H, R>, StoreError> {
        let http = Arc::new(http);
        let kv = BranchKv::new(
            self.repository.clone(),
            &self.name,
            Arc::clone(&http),
            random,
        )?
        .message(MOVED)?
        .message_for(|key| format!("herald: {}", key.join("/")))
        .making_branch(Change::new(MADE).create("README.md", README))?;
        let records = BranchRecords {
            branch: self,
            kv,
            http,
        };
        records
            .rewritten(
                options.seal.clone().map(Seal::new).as_ref(),
                options.attempts,
            )
            .await?;
        Ok(RecordStore::new(records).with(options))
    }

    /// Why a write found neither the repository nor its branch, on a forge
    /// that makes no branch without history in a repository holding others.
    fn unbranched(&self) -> StoreError {
        let forge = self.repository.forge();
        let holds = match forge {
            Forge::GitLab => "project",
            Forge::GitHub | Forge::Forgejo => "repository",
        };
        StoreError::unavailable(format_args!(
            "{forge} found no {holds} {repository} with a branch {branch}; make the branch once, with no history, such as with `git switch --orphan {branch} && git commit --allow-empty -m \"{MADE}\" && git push origin {branch}`",
            repository = self.repository.path(),
            branch = self.name
        ))
    }
}

/// A [`Branch`] reached through `Http`: where a [`BranchStore`] keeps its
/// records, each a value of Lunarlight's branch store at the key of its
/// path's segments.
#[derive(Debug)]
pub struct BranchRecords<H, R> {
    branch: Branch,
    kv: BranchKv<Arc<H>, R>,
    http: Arc<H>,
}

/// The key of the record, or of the directory of records, at `path`.
fn key(path: &str) -> Vec<String> {
    path.split('/').map(ToOwned::to_owned).collect()
}

/// The path of each of `parts`, what the key of `directory` is followed by.
fn inside(directory: &str, parts: Vec<String>) -> Vec<String> {
    parts
        .into_iter()
        .map(|part| format!("{directory}/{part}"))
        .collect()
}

/// What `error` of the record at `path` says: that it cannot be read where
/// what stands there is not one herald wrote.
fn told(path: &str, error: lunarlight_store::StoreError) -> StoreError {
    match error.failed() {
        FailedKind::Foreign => StoreError::unreadable(path, error.reason()),
        _ => error.into(),
    }
}

/// Why the write of the record at `path` failed: how `branch` is made by
/// hand where the forge refused the write for want of it, and else what
/// `error` says.
fn unwritten(branch: &Branch, path: &str, error: lunarlight_store::StoreError) -> StoreError {
    if NoBranch::caused(&error) && branch.repository.forge() != Forge::GitHub {
        return branch.unbranched();
    }
    told(path, error)
}

impl<H: Http + Send, R: Random> RecordBackend for BranchRecords<H, R> {
    fn one_at_a_time(&self) -> bool {
        true
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        kv::read(&self.kv, &key(path))
            .await
            .map_err(|error| told(path, error))
    }

    async fn read_earlier(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        kv::unrefused(kv::read(&self.kv, &key(path)).await).map_err(|error| told(path, error))
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        Ok(inside(directory, self.kv.parts(&key(directory)).await?))
    }

    async fn list_earlier(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let parts = kv::unrefused(self.kv.parts(&key(directory)).await)?;
        Ok(inside(directory, parts))
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        kv::write(&self.kv, &key(path), bytes, replacing)
            .await
            .map_err(|error| unwritten(&self.branch, path, error))
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        kv::remove(&self.kv, &key(path), replacing)
            .await
            .map_err(|error| told(path, error))
    }
}
