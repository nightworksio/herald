//! What GitLab's REST API is called and reached at, which its sources and
//! stores share.

use lunarlight_forge::GITLAB_API;

/// GitLab.com's REST API.
pub const API: &str = GITLAB_API;

/// The variable naming the base URL of the REST API of the GitLab a CI/CD
/// job runs on, as GitLab sets it.
pub const CI_API_V4_URL: &str = "CI_API_V4_URL";

/// The variable naming the project a CI/CD job runs for, by its path, as
/// GitLab sets it.
pub const CI_PROJECT_PATH: &str = "CI_PROJECT_PATH";
