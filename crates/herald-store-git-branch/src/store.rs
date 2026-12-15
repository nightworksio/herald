use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use herald_records::RecordStore;
use herald_wire::github;
use lunarlight_http::Http;
use lunarlight_secret::Secret;

use crate::written::Written;

/// The branch the records are kept on.
const BRANCH: &str = "herald-state";

/// Where the records are kept: a repository's branch, reached with a token
/// that may push to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitBranch {
    pub(crate) api: String,
    pub(crate) repository: String,
    pub(crate) branch: String,
    pub(crate) token: Secret<String>,
}

impl GitBranch {
    /// The branch `branch` of `repository` (`owner/name`), or `herald-state`,
    /// reached at `api` or GitHub's own API with `token`.
    #[must_use]
    pub fn new(
        repository: &str,
        token: Secret<String>,
        branch: Option<&str>,
        api: Option<&str>,
    ) -> Self {
        Self {
            api: github::api(api),
            repository: repository.to_owned(),
            branch: branch.unwrap_or(BRANCH).to_owned(),
            token,
        }
    }

    /// The base URL of the API it reaches.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// The store kept on the branch, reached through `http`.
    #[must_use]
    pub fn store<H: Http>(self, http: H) -> GitBranchStore<H> {
        RecordStore::new(BranchRecords {
            branch: self,
            http,
            branched: Arc::default(),
            written: Arc::default(),
        })
    }
}

/// A [`GitBranch`] reached through `Http`: where a [`GitBranchStore`] keeps
/// its records.
#[derive(Debug, Clone)]
pub struct BranchRecords<H> {
    pub(crate) branch: GitBranch,
    pub(crate) http: H,
    /// Whether the run has found the branch there, or made it.
    pub(crate) branched: Arc<AtomicBool>,
    pub(crate) written: Arc<Mutex<Written>>,
}

/// The store a [`GitBranch`] keeps.
pub type GitBranchStore<H> = RecordStore<BranchRecords<H>>;
