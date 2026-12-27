//! A repository's CODEOWNERS file read from its forge, and a GitLab
//! top-level `@name` looked up as a group or a person (ADR-0073).

use herald_core::{
    AreaKind, Codeowners, Dialect, KeptCodeowners, MOST_CODEOWNERS_READ, status, unreserved,
};
use herald_kinds::{Codeowning, Found, Unpolled};
use herald_ports::{Answered as _, Answering as _};
use herald_wire::{SourceError, answered};
use lunarlight_http::DynHttp;

use crate::asked::{Unasked, file};
use crate::limited::limited;
use crate::{Forge, Origin, Token};

/// What a CODEOWNERS file is called in an error.
const FILE: &str = "CODEOWNERS file";

/// What GitLab's listing of users by name is called in an error.
const USERS: &str = "user lookup";

/// What GitLab's group is called in an error.
const GROUP: &str = "group lookup";

/// The dialect `forge` writes its CODEOWNERS files in.
pub(crate) const fn dialect(forge: Forge) -> Dialect {
    match forge {
        Forge::GitHub => Dialect::GitHub,
        Forge::GitLab => Dialect::GitLab,
        Forge::Forgejo => Dialect::Forgejo,
    }
}

/// The CODEOWNERS file of the repository at `origin`, read with `token`
/// at `reference` or the default branch, from the first of
/// `codeowning.0`'s places it is found at, asked through `http`; none
/// where it is at none. The place `codeowning.1` was kept from, where it
/// was read under the same dialect and bounds, is asked conditionally,
/// and an unchanged file there is the kept one, read from its kept text
/// and not downloaded (ADR-0074). No more of an answer is downloaded than
/// `codeowning.most` bytes, or the bytes a file is read by default where
/// that is more, so a forge's error answer still reads: a longer file is
/// refused unread.
///
/// # Errors
///
/// Where a place cannot be asked, or the forge answers other than with
/// the file, that it is unchanged, or that it is not there.
pub(crate) async fn found(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    reference: Option<&str>,
    (codeowning, kept): (&Codeowning, Option<&KeptCodeowners>),
) -> Result<Option<Found>, Unpolled> {
    let dialect = dialect(origin.forge());
    let kept = kept.filter(|kept| kept.fits(dialect, codeowning.bounds()));
    for path in &codeowning.paths {
        let mut etag = kept
            .filter(|kept| kept.path == *path)
            .map(|kept| kept.etag.as_str());
        let most = codeowning.most.max(MOST_CODEOWNERS_READ);
        let read = loop {
            let asked = origin.raw((path, reference), token, most);
            let read = match file(http, FILE, asked, etag).await {
                Err(Unasked::Unread(SourceError::TooLarge { .. })) => {
                    return Ok(Some(Found {
                        path: path.clone(),
                        file: Codeowners::longer(dialect, codeowning.most),
                        etag: None,
                    }));
                }
                Err(Unasked::Unread(SourceError::Answered {
                    status: status::NOT_FOUND,
                    ..
                })) => break None,
                read => read?,
            };
            if read.is_some() {
                break read;
            }
            if let Some(file) = kept.and_then(KeptCodeowners::file) {
                return Ok(Some(Found {
                    path: path.clone(),
                    file,
                    etag: None,
                }));
            }
            etag = None;
        };
        if let Some(raw) = read {
            return Ok(Some(Found {
                path: path.clone(),
                file: Codeowners::within(dialect, raw.content(), codeowning.bounds()),
                etag: raw.etag().map(ToOwned::to_owned),
            }));
        }
    }
    Ok(None)
}

/// Whether `name` is a GitLab namespace's path: letters, digits, `_`,
/// `.` and `-`, so a lookup of it names nothing else.
fn namespaced(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
}

/// What the GitLab top-level `@name` `written` is, by GitLab's listing of
/// users by name and its group of that path, read with `token` under the
/// API of `origin` through `http`: a person, a group, or of kind name
/// where GitLab tells neither or refuses to.
///
/// # Errors
///
/// Where GitLab cannot be reached.
pub(crate) async fn named(
    http: &(dyn DynHttp + '_),
    (origin, token): (&Origin, Option<&Token>),
    written: &str,
) -> Result<AreaKind, Unpolled> {
    let name = written.strip_prefix('@').unwrap_or(written);
    if origin.forge() != Forge::GitLab || !namespaced(name) {
        return Ok(AreaKind::Name);
    }
    let users = origin.rooted(&format!("/users?username={}", unreserved(name)), token);
    let answer = http.answer(users).await.map_err(Unpolled::unreachable)?;
    if let Some(limited) = limited(Forge::GitLab, USERS, &answer) {
        return Err(limited);
    }
    let listed = answered(USERS, &answer).is_ok()
        && serde_json::from_slice::<Vec<serde::de::IgnoredAny>>(answer.whole())
            .is_ok_and(|users| !users.is_empty());
    if listed {
        return Ok(AreaKind::Person);
    }
    let group = origin.rooted(&format!("/groups/{}", unreserved(name)), token);
    let answer = http.answer(group).await.map_err(Unpolled::unreachable)?;
    if let Some(limited) = limited(Forge::GitLab, GROUP, &answer) {
        return Err(limited);
    }
    Ok(if answered(GROUP, &answer).is_ok() {
        AreaKind::Group
    } else {
        AreaKind::Name
    })
}

#[cfg(test)]
mod tests;
