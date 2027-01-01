//! What herald's own queue reads beside its entries: whether a pull
//! request is merged, the parents of a commit the forge itself made and
//! signed, and the methods the repository allows a merge by (ADR-0087).

use herald_core::merging::Method;
use herald_kinds::{Methods, Unpolled};
use lunarlight_forge::State;
use lunarlight_http::DynHttp;

use super::ForgeMergeReader;
use super::asking::PULL;
use crate::Forge;

/// What a commit read is named in a refusal.
const COMMIT: &str = "the commit herald's update made";

/// What a repository's settings read is named in a refusal.
const SETTINGS: &str = "the repository's merge settings";

/// Whether the pull request `number` is merged.
pub(super) async fn merged(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    number: u64,
) -> Result<bool, Unpolled> {
    let asked = reader.repository()?.pull(number);
    let pull = reader.needed(http, PULL, asked).await?;
    Ok(pull.state() == State::Merged)
}

/// The committer GitHub signs the commits it makes through its own API
/// for: `signer`, or on github.com its own where `signer` is none; none on
/// any other forge.
fn signing<'s>(reader: &ForgeMergeReader, signer: Option<&'s str>) -> Option<&'s str> {
    if reader.forge() != Forge::GitHub {
        return None;
    }
    signer.or_else(|| herald_wire::github::web_flow(reader.origin.api()))
}

/// The parents of the commit `sha` where GitHub made and signed it through
/// its own API for the committer [`signing`] names; none elsewhere.
pub(super) async fn forge_made(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (sha, signer): (&str, Option<&str>),
) -> Result<Option<Vec<String>>, Unpolled> {
    let Some(signer) = signing(reader, signer) else {
        return Ok(None);
    };
    crate::forge::named(sha, COMMIT)?;
    let asked = reader.repository()?.commit(sha);
    let commit = reader.needed(http, COMMIT, asked).await?;
    let made = commit.verified() == Some(true)
        && commit
            .committer()
            .is_some_and(|committer| committer.email() == signer);
    Ok(made.then(|| commit.parents().to_vec()))
}

/// Each method of `allowed` the settings allow, and whether every one of
/// them was said.
fn allowing(allowed: &[(Method, Option<bool>)]) -> Methods {
    Methods {
        allowed: allowed
            .iter()
            .filter(|(_, allows)| *allows == Some(true))
            .map(|(method, _)| *method)
            .collect(),
        whole: allowed.iter().all(|(_, allows)| allows.is_some()),
    }
}

/// The methods the repository allows a merge by: on GitLab the one its
/// project merges by, and a squash where its squash setting allows one.
pub(super) async fn methods(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
) -> Result<Methods, Unpolled> {
    let asked = reader.repository()?.details();
    let details = reader.needed(http, SETTINGS, Ok(asked)).await?;
    let allows = details.merge();
    let merge = (Method::Merge, allows.merge());
    let squash = (Method::Squash, allows.squash());
    let rebase = (Method::Rebase, allows.rebase());
    let fast_forward = (Method::FastForward, allows.fast_forward());
    Ok(match reader.forge() {
        Forge::GitHub => allowing(&[merge, squash, rebase]),
        Forge::GitLab => allowing(&[merge, rebase, fast_forward, squash]),
        Forge::Forgejo => allowing(&[merge, squash, rebase, fast_forward]),
    })
}

#[cfg(test)]
mod tests;
