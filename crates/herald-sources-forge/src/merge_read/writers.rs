//! Who besides herald may write a GitHub repository's branches, as its read
//! credential lets GitHub say (ADR-0087): each workflow file on the queue's
//! branch whose run's token may write the repository's contents, and each
//! App installed on the repository's owner with Contents write.

use herald_kinds::{Unpolled, Writers, WritingApp};
use herald_wire::yaml::{MOST_BYTES, options, why};
use lunarlight_ci::workflow::{Access, Workflow, WorkflowKind};
use lunarlight_forge::{Entry, EntryKind, Installation, Raw};
use lunarlight_http::DynHttp;
use lunarlight_yaml::Kind;

use super::ForgeMergeReader;
use super::asking::{MOST_LISTED, there};
use crate::asked::file;

/// Where GitHub keeps a repository's workflow files.
const WORKFLOWS: &str = ".github/workflows";

/// The most workflow files read.
const MOST_WORKFLOWS: usize = 100;

/// What a workflow file's listing is named in a refusal.
const LISTING: &str = "the repository's workflow files";

/// What a workflow file read is named in a refusal.
const WORKFLOW: &str = "a workflow file";

/// What the repository's default workflow permissions are named in a
/// refusal.
const DEFAULTS: &str = "the repository's default workflow permissions";

/// What an owner's App installations are named in a refusal.
const INSTALLATIONS: &str = "the Apps installed on the repository's owner";

/// The access that writes, as GitHub names it.
const WRITE: &str = "write";

/// The scope of a repository's contents, as GitHub names it.
const CONTENTS: &str = "contents";

/// An installation's repository selection that holds every repository.
const EVERY: &str = "all";

/// Whether a workflow's jobs may write the repository's contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writes {
    /// A job's permissions grant it.
    Yes,
    /// No job's do.
    No,
    /// A job sets no permissions, nor does the workflow, so it takes the
    /// repository's default.
    ByDefault,
}

/// Who besides herald may write the repository `reader` reads, its
/// workflow files read on `branch`.
pub(super) async fn writers(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Writers {
    let mut writers = Writers::default();
    let default_writes = defaults(reader, http)
        .await
        .map_err(|error| said(DEFAULTS, error));
    match workflows(reader, http, branch).await {
        Ok(read) => {
            for (path, verdict) in read {
                match (verdict, &default_writes) {
                    (Ok(Writes::Yes), _) | (Ok(Writes::ByDefault), Ok(true)) => {
                        writers.workflows.push(path);
                    }
                    (Ok(Writes::No), _) | (Ok(Writes::ByDefault), Ok(false)) => {}
                    (Ok(Writes::ByDefault), Err(why)) => writers.unread.push(format!(
                        "whether {path} may write: it sets no permissions, so it takes the repository's default, and {why}"
                    )),
                    (Err(why), _) => writers.unread.push(format!("{path} could not be read: {why}")),
                }
            }
        }
        Err(error) => writers.unread.push(said(LISTING, error)),
    }
    match apps(reader, http).await {
        Ok(apps) => writers.apps = apps,
        Err(why) => writers.unread.push(why),
    }
    writers
}

/// Whether the repository's default workflow permissions write.
async fn defaults(reader: &ForgeMergeReader, http: &(dyn DynHttp + '_)) -> Result<bool, Unpolled> {
    let asked = reader.repository()?.workflow_permissions();
    let defaults = reader.asked(http, DEFAULTS, asked).await?;
    let unsaid = || Unpolled::Unreadable("GitHub did not say them".to_owned());
    Ok(defaults.ok_or_else(unsaid)?.writes())
}

/// `error`, met reading `what`, said.
fn said(what: &str, error: Unpolled) -> String {
    format!("{what} could not be read: {}", error.into_reason())
}

/// Each workflow file on `branch`, by its path, and whether its jobs may
/// write the repository's contents, or why it was not read.
async fn workflows(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    branch: &str,
) -> Result<Vec<(String, Result<Writes, String>)>, Unpolled> {
    let asked = reader.repository()?.directory(branch, Some(WORKFLOWS));
    let Some(listed) = reader.asked(http, LISTING, asked).await? else {
        return Ok(Vec::new());
    };
    if !listed.whole() {
        return Err(Unpolled::Unreadable(
            "GitHub listed only a part of them".to_owned(),
        ));
    }
    let files: Vec<&Entry> = listed
        .items()
        .iter()
        .filter(|entry| {
            matches!(entry.kind(), EntryKind::File | EntryKind::Executable)
                && std::path::Path::new(entry.path())
                    .extension()
                    .is_some_and(|extension| extension == "yml" || extension == "yaml")
        })
        .collect();
    if files.len() > MOST_WORKFLOWS {
        return Err(Unpolled::Unreadable(format!(
            "it holds more than {MOST_WORKFLOWS} workflow files, and herald reads no more"
        )));
    }
    let mut read = Vec::new();
    for entry in files {
        let verdict = if entry.size().is_some_and(|size| size > MOST_BYTES) {
            Err(format!("it is larger than {MOST_BYTES} bytes"))
        } else {
            text(reader, http, (entry.path(), branch))
                .await
                .and_then(|text| written(&text))
        };
        read.push((entry.path().to_owned(), verdict));
    }
    Ok(read)
}

/// The text of the file at `path` on `branch`, or why it was not read.
async fn text(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (path, branch): (&str, &str),
) -> Result<String, String> {
    let asked = reader.origin.raw(
        (path, Some(branch)),
        reader.token.as_ref(),
        reader.origin.reading().parse,
    );
    let content = file(http, WORKFLOW, asked, None)
        .await
        .map_err(|unasked| Unpolled::from(unasked).into_reason())?
        .map(Raw::into_content)
        .unwrap_or_default();
    if u64::try_from(content.len()).unwrap_or(u64::MAX) > MOST_BYTES {
        return Err(format!("it is larger than {MOST_BYTES} bytes"));
    }
    String::from_utf8(content).map_err(|_| "it is not UTF-8".to_owned())
}

/// Whether the jobs of the workflow `text` may write the repository's
/// contents: each job by its own permissions, else by the workflow's, else
/// by the repository's default; or why it was not read.
fn written(text: &str) -> Result<Writes, String> {
    let workflow = match Workflow::read(text, &options()) {
        Ok(workflow) => workflow,
        Err(error) => {
            return match error.reason() {
                WorkflowKind::Yaml(Kind::Empty) => Ok(Writes::No),
                WorkflowKind::Yaml(kind) => Err(format!("it is a file {}", why(kind, &error))),
                _ => Err(format!("it is a file that is not a workflow ({error})")),
            };
        }
    };
    let top = workflow.permissions();
    let mut writes = Writes::No;
    for job in workflow.jobs() {
        match job.permissions().or(top) {
            Some(permissions) if permissions.access(CONTENTS) == Access::Write => {
                return Ok(Writes::Yes);
            }
            Some(_) => {}
            None => writes = Writes::ByDefault,
        }
    }
    Ok(writes)
}

/// Each App installed on the repository's owner with Contents write, or
/// why they could not be read.
async fn apps(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
) -> Result<Vec<WritingApp>, String> {
    let fail = |error: Unpolled| said(INSTALLATIONS, error);
    let repository = reader.repository().map_err(fail)?;
    let owner = reader
        .origin
        .path()
        .split_once('/')
        .map_or(reader.origin.path(), |(owner, _)| owner);
    let asked = repository
        .api()
        .organization(owner)
        .and_then(|owner| owner.installations());
    let listed = reader
        .asked(http, INSTALLATIONS, asked)
        .await
        .map_err(fail)?
        .ok_or_else(|| {
            format!(
                "{INSTALLATIONS} could not be read: GitHub lists an organization's Apps to its owners alone and a user's to that user alone, and named none here"
            )
        })?;
    if !listed.whole() {
        return Err(format!(
            "{INSTALLATIONS} could not be read: the owner has {MOST_LISTED} or more, and herald reads no more"
        ));
    }
    let writing = listed
        .items()
        .iter()
        .filter(|installed| {
            installed
                .permissions()
                .iter()
                .any(|(scope, level)| scope == CONTENTS && level == WRITE)
        })
        .map(writing)
        .collect::<Option<_>>();
    there(writing, "App an installation is of").map_err(fail)
}

/// The App `installed` is of, where GitHub names it.
fn writing(installed: &Installation) -> Option<WritingApp> {
    Some(WritingApp {
        name: installed.slug()?.to_owned(),
        id: installed.app()?,
        client_id: installed.client_id().map(ToOwned::to_owned),
        installation: installed.id(),
        every: installed.selection() == Some(EVERY),
    })
}

#[cfg(test)]
mod tests;
