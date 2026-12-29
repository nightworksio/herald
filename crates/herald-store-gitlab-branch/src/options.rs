use herald_core::SecretRef;
use schemars::JsonSchema;
use serde::Deserialize;

/// The gitlab-branch store's options in `herald.toml` (ADR-0006,
/// ADR-0103).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StoreOptions {
    /// The project, by its path such as `group/name`; the run's own, as
    /// GitLab CI/CD sets `CI_PROJECT_PATH`, where absent.
    pub repository: Option<String>,
    /// The branch the records are kept on; `herald-state` where absent.
    /// herald's first write makes it in an empty project; in one that
    /// holds other branches it is made once, with no history, such as with
    /// `git switch --orphan herald-state`.
    pub branch: Option<String>,
    /// The secret holding a token that may create commits on the branch
    /// through GitLab's REST API: a fine-grained personal access token
    /// with the project's Commit: Create, Branch: Read and Repository:
    /// Read, and Project: Read where herald makes the branch in an empty
    /// project, or a project access token with the `api` scope, which reaches
    /// every API call its role may make in the project. A CI/CD job token
    /// cannot create commits through the API.
    pub token: SecretRef,
    /// The REST API's base URL, such as a GitLab Self-Managed or GitLab
    /// Dedicated instance's `https://gitlab.example/api/v4`. Where absent,
    /// it is the run's own, as GitLab CI/CD sets `CI_API_V4_URL`, when the
    /// store names no repository, and GitLab.com's when it names one.
    pub api: Option<String>,
    /// The secret holding the key every record is sealed with, such as
    /// `HERALD_STORE_KEY`: whoever can write the project could otherwise
    /// forge records herald trusts (ADR-0005).
    pub key: SecretRef,
}
