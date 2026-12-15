//! Who besides herald may write a GitHub repository's branches, as its read
//! credential lets GitHub say (ADR-0087): each workflow file on the queue's
//! branch whose run's token may write the repository's contents, and each
//! App installed on the repository's owner with Contents write.

use herald_kinds::{Unpolled, Writers, WritingApp};
use herald_ports::{Answered as _, Answering as _};
use herald_wire::yaml::{MOST_BYTES, Yaml, get};
use lunarlight_http::DynHttp;
use serde::Deserialize;

use super::ForgeMergeReader;
use crate::Forge;
use crate::forge::whole;
use crate::limited::checked;

/// Where GitHub keeps a repository's workflow files.
const WORKFLOWS: &str = ".github/workflows";

/// The most workflow files read.
const MOST_WORKFLOWS: usize = 100;

/// The most of an owner's App installations listed.
const MOST_INSTALLATIONS: usize = 100;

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

/// The permission that grants every scope write.
const WRITE_ALL: &str = "write-all";

/// The scope of a repository's contents, as GitHub names it.
const CONTENTS: &str = "contents";

/// The type of a directory's entry that is a file, as GitHub names it.
const FILE: &str = "file";

/// An installation's repository selection that holds every repository.
const EVERY: &str = "all";

/// An entry of a directory GitHub lists.
#[derive(Deserialize)]
struct Entry {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    size: u64,
}

/// A repository's default workflow permissions.
#[derive(Deserialize)]
struct Defaults {
    default_workflow_permissions: String,
}

/// An owner's App installations, as GitHub lists them.
#[derive(Deserialize)]
struct Installations {
    #[serde(default)]
    installations: Vec<Installation>,
}

/// An App's installation, as GitHub lists it.
#[derive(Deserialize)]
struct Installation {
    id: u64,
    app_id: u64,
    app_slug: String,
    client_id: Option<String>,
    repository_selection: String,
    #[serde(default)]
    permissions: std::collections::BTreeMap<String, String>,
}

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
    let defaults = match reader.get("/actions/permissions/workflow") {
        Ok(request) => reader.read::<Defaults>(http, request, DEFAULTS).await,
        Err(error) => Err(error),
    };
    let default_writes = match defaults {
        Ok(Some(defaults)) => Ok(defaults.default_workflow_permissions == WRITE),
        Ok(None) => Err(format!(
            "{DEFAULTS} could not be read: GitHub did not say them"
        )),
        Err(error) => Err(said(DEFAULTS, error)),
    };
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
    let listing = reader.get(&format!(
        "/contents/{WORKFLOWS}?ref={}",
        herald_core::unreserved(branch)
    ))?;
    let Some(entries) = reader.read::<Vec<Entry>>(http, listing, LISTING).await? else {
        return Ok(Vec::new());
    };
    let files: Vec<Entry> = entries
        .into_iter()
        .filter(|entry| {
            entry.kind == FILE
                && std::path::Path::new(&entry.path)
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
        let verdict = if entry.size > MOST_BYTES {
            Err(format!("it is larger than {MOST_BYTES} bytes"))
        } else {
            text(reader, http, (&entry.path, branch))
                .await
                .and_then(|text| written(&text))
        };
        read.push((entry.path, verdict));
    }
    Ok(read)
}

/// The text of the file at `path` on `branch`, or why it was not read.
async fn text(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
    (path, branch): (&str, &str),
) -> Result<String, String> {
    let request = reader
        .origin
        .file_request((path, Some(branch)), reader.token.as_ref(), None)
        .map_err(Unpolled::into_reason)?;
    let answer = http
        .answer(request)
        .await
        .map_err(|error| Unpolled::unreachable(error).into_reason())?;
    checked(Forge::GitHub, WORKFLOW, &answer).map_err(Unpolled::into_reason)?;
    if u64::try_from(answer.whole().len()).unwrap_or(u64::MAX) > MOST_BYTES {
        return Err(format!("it is larger than {MOST_BYTES} bytes"));
    }
    String::from_utf8(answer.body.unwrap_or_default()).map_err(|_| "it is not UTF-8".to_owned())
}

/// Whether the jobs of the workflow `text` may write the repository's
/// contents: each job by its own permissions, else by the workflow's, else
/// by the repository's default; or why it was not read.
fn written(text: &str) -> Result<Writes, String> {
    let Some(workflow) =
        herald_wire::yaml::loaded(text).map_err(|why| format!("it is a file {why}"))?
    else {
        return Ok(Writes::No);
    };
    let top = get(&workflow, "permissions");
    let mut writes = Writes::No;
    for (_, job) in get(&workflow, "jobs")
        .and_then(Yaml::as_hash)
        .into_iter()
        .flatten()
    {
        match get(job, "permissions").or(top) {
            Some(permissions) if grants(permissions) => return Ok(Writes::Yes),
            Some(_) => {}
            None => writes = Writes::ByDefault,
        }
    }
    Ok(writes)
}

/// Whether `permissions`, as a workflow or a job writes them, grants write
/// to the repository's contents.
fn grants(permissions: &Yaml) -> bool {
    match permissions {
        Yaml::String(all) => all == WRITE_ALL,
        Yaml::Hash(_) => get(permissions, CONTENTS).and_then(Yaml::as_str) == Some(WRITE),
        _ => false,
    }
}

/// Each App installed on the repository's owner with Contents write, or
/// why they could not be read.
async fn apps(
    reader: &ForgeMergeReader,
    http: &(dyn DynHttp + '_),
) -> Result<Vec<WritingApp>, String> {
    let fail = |error: Unpolled| said(INSTALLATIONS, error);
    let owner = reader
        .origin
        .path()
        .split_once('/')
        .map_or(reader.origin.path(), |(owner, _)| owner);
    let owner = whole(owner, "owner").map_err(fail)?;
    let request = reader.rooted(&format!(
        "/orgs/{owner}/installations?per_page={MOST_INSTALLATIONS}"
    ));
    let listed: Installations = reader
        .read(http, request, INSTALLATIONS)
        .await
        .map_err(fail)?
        .ok_or_else(|| {
            format!(
                "{INSTALLATIONS} could not be read: GitHub lists an organization's Apps to its owners alone and a user's to that user alone, and named none here"
            )
        })?;
    if listed.installations.len() >= MOST_INSTALLATIONS {
        return Err(format!(
            "{INSTALLATIONS} could not be read: the owner has {MOST_INSTALLATIONS} or more, and herald reads no more"
        ));
    }
    Ok(listed
        .installations
        .into_iter()
        .filter(|installed| installed.permissions.get(CONTENTS).map(String::as_str) == Some(WRITE))
        .map(|installed| WritingApp {
            name: installed.app_slug,
            id: installed.app_id,
            client_id: installed.client_id,
            installation: installed.id,
            every: installed.repository_selection == EVERY,
        })
        .collect())
}

#[cfg(test)]
mod tests;
