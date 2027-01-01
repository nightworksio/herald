//! The static signed log committed to its branch in one commit, the branch
//! moved to it only where its head is still the commit's parent
//! (ADR-0060).

use herald_core::Publication;
use herald_kinds::GITHUB_REPOSITORY;
use herald_peers::pages::Log;
use herald_wire::git::{Branch, Entry, Onto, Unwritten};
use lunarlight_http::Http;
use lunarlight_signature::digest::Hash;

use crate::announce::Stop;
use crate::prepare::PreparedPages;

/// The commit writing `files`, each by its path, to the branch `name` of
/// `pages`, and how many entries it wrote or removed: where the branch's
/// head is the commit `held` names, the files whose digest `held` does not
/// hold, over the head's tree, with each file `held` holds that `files` no
/// longer does removed; else every file, over no tree.
///
/// # Errors
///
/// The branch's repository is unknown, GitHub could not be reached or
/// refused a step, or another run moved the branch first.
pub(super) async fn committed<H: Http>(
    http: &H,
    (pages, name): (&PreparedPages, &str),
    files: &[(String, String)],
    held: &Publication,
    log: Log,
) -> Result<(String, usize), Stop> {
    let (Some(repository), Some(token)) = (pages.repository.as_deref(), pages.token.as_ref())
    else {
        return Err(Stop::Refused(format!(
            "{GITHUB_REPOSITORY} is not set; name the repository in [federation.pages], or run herald in the repository's CI"
        )));
    };
    let branch = Branch {
        api: &pages.api,
        repository,
        branch: name,
        token,
    };
    let tip = branch.head(http).await.map_err(stopped)?;
    let kept = tip.is_some() && held.commit == tip;
    let mut entries: Vec<Entry<'_>> = files
        .iter()
        .filter(|(path, body)| {
            !kept || held.files.get(path) != Some(&Hash::Sha256.field(body.as_bytes()))
        })
        .map(|(path, body)| Entry {
            path,
            text: Some(body),
        })
        .collect();
    entries.extend(
        held.files
            .keys()
            .filter(|path| kept && !files.iter().any(|(written, _)| written == *path))
            .map(|path| Entry { path, text: None }),
    );
    let onto = match tip.as_deref() {
        Some(tip) if kept => Onto::Head(tip),
        Some(tip) => Onto::Replaced(tip),
        None => Onto::Nothing,
    };
    let message = format!("herald: static log {}", log.sequence);
    let commit = branch
        .commit(http, (&message, &entries), onto)
        .await
        .map_err(stopped)?;
    Ok((commit, entries.len()))
}

/// Why the branch stopped the writing.
fn stopped(unwritten: Unwritten) -> Stop {
    match unwritten {
        Unwritten::Moved => Stop::Store(
            "another run moved the static log's branch first; the next run writes the log again"
                .to_owned(),
        ),
        Unwritten::Unreachable(why) => Stop::Unreachable(why),
        Unwritten::Refused(why) => Stop::Refused(why),
    }
}
