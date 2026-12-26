//! The Actions cache access GitHub gives a run's job (ADR-0005).

use lunarlight_ci::results::CACHE_MODE;

/// The page naming each cache access and the triggers given read alone.
const MODE_DOCS: &str =
    "https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching";

/// Where a run's job may save.
const SAVES: &str = "run herald on push, schedule, workflow_dispatch or repository_dispatch, whose runs on the default branch save";

/// The cache access a job is given, as [`CACHE_MODE`] names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    /// `read`: restores, and saves nothing.
    Read,
    /// `write`: restores and saves.
    Write,
    /// `write-only`: saves, and restores nothing.
    WriteOnly,
    /// `none`: neither.
    Nothing,
}

impl Access {
    /// The access `value` names, where it names one.
    fn named(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            "write-only" => Some(Self::WriteOnly),
            "none" => Some(Self::Nothing),
            _ => None,
        }
    }
}

/// Why the run saves no generation where the cache access `mode` names
/// lets it save none, and none where it saves or no access is named.
///
/// # Errors
///
/// Where the access lets the run restore nothing: the store reads its
/// records before each write, so no run of it can work there.
pub(crate) fn limited(mode: Option<&str>) -> Result<Option<String>, String> {
    let Some(mode) = mode else {
        return Ok(None);
    };
    match Access::named(mode) {
        Some(Access::Write) => Ok(None),
        Some(Access::Read) => Ok(Some(format!(
            "GitHub gives this run's job read-only access to the Actions cache ({CACHE_MODE} is read), as it does for a trigger someone outside the repository can fire or where the workflow sets cache-mode: read, so herald reads its records and saves none; {SAVES} ({MODE_DOCS})"
        ))),
        Some(Access::WriteOnly | Access::Nothing) => Err(format!(
            "GitHub lets this run's job restore nothing from the Actions cache ({CACHE_MODE} is {mode}), and the actions-cache store reads its records before it writes any; give herald's job cache-mode: write, or read where it only reads ({MODE_DOCS})"
        )),
        None => Ok(Some(format!(
            "{CACHE_MODE} is {mode}, which herald does not know, so it saves nothing to the Actions cache from this run ({MODE_DOCS})"
        ))),
    }
}

/// Why a generation is not saved where the cache service denies the job the
/// save.
pub(crate) fn denied() -> String {
    format!(
        "GitHub denied this run's job a save to the Actions cache, so herald reads its records and saves none; {SAVES} ({MODE_DOCS})"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_only_cache_refuses_writes_and_one_that_restores_nothing_refuses_the_store() {
        assert_eq!(limited(None), Ok(None));
        assert_eq!(limited(Some("write")), Ok(None));
        let read = limited(Some("read")).unwrap().unwrap();
        assert!(
            read.starts_with(
                "GitHub gives this run's job read-only access to the Actions cache (ACTIONS_CACHE_MODE is read)"
            ),
            "{read}"
        );
        for restoring_nothing in ["write-only", "none"] {
            let refused = limited(Some(restoring_nothing)).unwrap_err();
            assert!(
                refused.starts_with(&format!(
                    "GitHub lets this run's job restore nothing from the Actions cache (ACTIONS_CACHE_MODE is {restoring_nothing})"
                )),
                "{refused}"
            );
        }
        let unknown = limited(Some("later")).unwrap().unwrap();
        assert!(
            unknown.starts_with("ACTIONS_CACHE_MODE is later, which herald does not know"),
            "{unknown}"
        );
    }
}
