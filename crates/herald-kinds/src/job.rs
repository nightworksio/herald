//! What a GitHub Actions job's own token, `GITHUB_TOKEN`, needs for a
//! permit's requests, as an entry of the workflow's `permissions:` grants
//! it (ADR-0100).

use std::fmt;

/// The page saying a GitHub Actions job's own token reaches the repository
/// that contains the workflow alone.
pub const JOB_TOKEN_DOCS: &str =
    "https://docs.github.com/en/actions/concepts/security/github_token";

/// The page listing every entry of a workflow's `permissions:`.
pub const PERMISSIONS_DOCS: &str = "https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions";

/// Which credential makes a permit's requests in a GitHub Actions job, and
/// what the job's `permissions:` grants its own token for them where that
/// credential is the job's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Never the job's own token: another platform's credential, an App's
    /// JWT, or a person's token.
    Apart,
    /// The job itself, whichever credential the config names.
    Itself(Grant),
    /// The source's `token`, where it names the secret `GITHUB_TOKEN` and
    /// the source reads as no App.
    Token(Grant),
    /// The `write` credential, the source's or its merge queue's, where its
    /// `token` names the secret `GITHUB_TOKEN`.
    Write(Grant),
}

/// What a job's `permissions:` grants its own token for a permit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    /// Each of these entries; none where the token needs no entry.
    Entries(&'static [Entry]),
    /// Any one of these entries.
    Any(&'static [Entry]),
    /// No entry: the job's own token cannot make the requests, as this
    /// says.
    Cannot(&'static str),
    /// No entry GitHub's pages name, as this says.
    Unnamed(&'static str),
}

/// One entry of a workflow's `permissions:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// Its key.
    pub permission: JobPermission,
    /// Its access.
    pub access: Access,
}

/// A key of a workflow's `permissions:` that herald's requests need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JobPermission {
    /// `actions`.
    Actions,
    /// `checks`.
    Checks,
    /// `contents`.
    Contents,
    /// `id-token`.
    IdToken,
    /// `issues`.
    Issues,
    /// `packages`.
    Packages,
    /// `pull-requests`.
    PullRequests,
    /// `security-events`.
    SecurityEvents,
    /// `statuses`.
    Statuses,
    /// `vulnerability-alerts`.
    VulnerabilityAlerts,
}

/// The access an entry of a workflow's `permissions:` grants; `write`
/// includes `read`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    /// `read`.
    Read,
    /// `write`.
    Write,
}

impl Entry {
    /// `permission: read`.
    #[must_use]
    pub const fn read(permission: JobPermission) -> Self {
        Self {
            permission,
            access: Access::Read,
        }
    }

    /// `permission: write`.
    #[must_use]
    pub const fn write(permission: JobPermission) -> Self {
        Self {
            permission,
            access: Access::Write,
        }
    }

    /// Whether `granted` grants what it does: the same key, at its access
    /// or more.
    #[must_use]
    pub fn granted_by(&self, granted: &Self) -> bool {
        self.permission == granted.permission && self.access <= granted.access
    }
}

impl JobPermission {
    /// Its key, as a workflow's `permissions:` writes it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Actions => "actions",
            Self::Checks => "checks",
            Self::Contents => "contents",
            Self::IdToken => "id-token",
            Self::Issues => "issues",
            Self::Packages => "packages",
            Self::PullRequests => "pull-requests",
            Self::SecurityEvents => "security-events",
            Self::Statuses => "statuses",
            Self::VulnerabilityAlerts => "vulnerability-alerts",
        }
    }
}

impl Access {
    /// Its value, as a workflow's `permissions:` writes it.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

impl Job {
    /// What the job's `permissions:` grants its own token, where it makes
    /// the requests.
    #[must_use]
    pub const fn grant(&self) -> Option<&Grant> {
        match self {
            Self::Apart => None,
            Self::Itself(grant) | Self::Token(grant) | Self::Write(grant) => Some(grant),
        }
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.permission.key(), self.access.value())
    }
}

impl fmt::Display for Grant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let listed = |entries: &[Entry], joined: &str| {
            entries
                .iter()
                .map(|entry| format!("`{entry}`"))
                .collect::<Vec<_>>()
                .join(joined)
        };
        match self {
            Self::Entries([]) => f.write_str("no entry"),
            Self::Entries(entries) => f.write_str(&listed(entries, " and ")),
            Self::Any(entries) => f.write_str(&listed(entries, " or ")),
            Self::Cannot(why) => write!(f, "none grants it: {why}"),
            Self::Unnamed(why) => write!(f, "none named: {why}"),
        }
    }
}

impl fmt::Display for Job {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Apart => f.write_str("never the job's token"),
            Self::Itself(grant) | Self::Token(grant) => write!(f, "{grant}"),
            Self::Write(grant) => write!(f, "with `write`: {grant}"),
        }
    }
}

#[cfg(test)]
mod tests;
