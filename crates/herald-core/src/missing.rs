//! What a poll makes of the repository, project or package its source
//! names answered as not found (ADR-0129).

use schemars::JsonSchema;
use serde::Deserialize;

/// What a poll makes of the repository, project or package its source
/// names answered as not found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Missing {
    /// A failed poll, counted towards `[run] failing_polls`.
    #[default]
    Fail,
    /// Nothing yet: read again at the next poll, and never a failed poll.
    Wait,
}
