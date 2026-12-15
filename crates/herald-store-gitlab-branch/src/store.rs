use herald_records::RecordStore;
use lunarlight_http::Http;
use lunarlight_secret::Secret;

/// The branch the records are kept on.
const BRANCH: &str = "herald-state";

/// Where the records are kept: a GitLab project's branch, reached with a
/// token that may create commits on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitLabBranch {
    pub(crate) api: String,
    pub(crate) repository: String,
    pub(crate) branch: String,
    pub(crate) token: Secret<String>,
}

impl GitLabBranch {
    /// The branch `branch` of the project `repository` (its path), or
    /// `herald-state`, reached at the REST API `api` with `token`.
    #[must_use]
    pub fn new(repository: &str, token: Secret<String>, branch: Option<&str>, api: &str) -> Self {
        Self {
            api: api.trim_end_matches('/').to_owned(),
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
    pub fn store<H: Http>(self, http: H) -> GitLabBranchStore<H> {
        RecordStore::new(BranchRecords { branch: self, http })
    }
}

/// A [`GitLabBranch`] reached through `Http`: where a
/// [`GitLabBranchStore`] keeps its records.
#[derive(Debug, Clone)]
pub struct BranchRecords<H> {
    pub(crate) branch: GitLabBranch,
    pub(crate) http: H,
}

/// The store a [`GitLabBranch`] keeps.
pub type GitLabBranchStore<H> = RecordStore<BranchRecords<H>>;
