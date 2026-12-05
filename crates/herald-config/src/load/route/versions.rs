//! A route's `versions`: a glob, or a glob or regular expression and what
//! it leaves out, each compiled as the config loads (ADR-0003).

use herald_core::{Pattern, VersionPattern, Versions};
use toml::Spanned;

use crate::file::{ChosenVersionsFile, VersionsFile};
use crate::load::Loader;

impl Loader<'_> {
    /// The versions `versions`, given by the route at `path`, takes, where
    /// it gives them; none where one of its keys is not written as it must
    /// be, which is named.
    pub(super) fn versions(
        &mut self,
        versions: Option<Spanned<VersionsFile>>,
        path: &str,
    ) -> Option<Option<Versions>> {
        let Some(versions) = versions else {
            return Some(None);
        };
        let (span, versions) = (versions.span(), versions.into_inner());
        let at = format!("{path}.versions");
        match read(versions, false) {
            Ok(versions) => Some(Some(versions)),
            Err((key, why)) => {
                let key = key.map_or_else(|| at.clone(), |key| format!("{at}.{key}"));
                self.error(&span, &key, why);
                None
            }
        }
    }
}

/// What `versions` takes, under a `not` where `inner` says; or the key
/// beneath `versions` that is not written as it must be, and why.
fn read(versions: VersionsFile, inner: bool) -> Result<Versions, (Option<String>, String)> {
    let chosen = match versions {
        VersionsFile::Glob(glob) => return Ok(Versions::glob(glob)),
        VersionsFile::Chosen(chosen) => chosen,
    };
    let ChosenVersionsFile { glob, regex, not } = chosen;
    let under = |key: &str| {
        Some(if inner {
            format!("not.{key}")
        } else {
            key.to_owned()
        })
    };
    if inner && not.is_some() {
        return Err((
            under("not"),
            "a not holds no not of its own; write what it never takes beside it".to_owned(),
        ));
    }
    let taken = match (glob, regex) {
        (Some(_), Some(_)) => {
            return Err((
                under("regex"),
                "glob and regex both choose versions; give one of them".to_owned(),
            ));
        }
        (Some(glob), None) => vec![VersionPattern::Glob(Pattern::new(glob))],
        (None, Some(regex)) => vec![VersionPattern::regex(&regex).map_err(|why| {
            (
                under("regex"),
                format!("\"{regex}\" takes no versions, as {why}"),
            )
        })?],
        (None, None) => Vec::new(),
    };
    let not = match not {
        Some(not) => read(*not, true)?.taken,
        None => Vec::new(),
    };
    if inner && taken.is_empty() {
        return Err((
            Some("not".to_owned()),
            "not names no versions, so it would leave out none; give glob or regex, or remove it"
                .to_owned(),
        ));
    }
    if taken.is_empty() && not.is_empty() {
        return Err((
            None,
            "versions names none, so it would take every version; give glob, regex or not, or remove versions".to_owned(),
        ));
    }
    Ok(Versions { taken, not })
}
