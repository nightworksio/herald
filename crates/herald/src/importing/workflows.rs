//! `herald import workflows`: the release-announcing steps of a forge's
//! workflow files, each known announcing action recognised by its `uses:`
//! at any ref, the secret its webhook or token is read from kept by its
//! name, and what the workflow runs on mapped (ADR-0097 decision 1). A
//! file is read no further than [`MOST_BYTES`], and told as not read where
//! it is larger or not UTF-8; it is read as [`workflow`] reads it, and
//! one holding more than [`herald_wire::yaml::MOST_VALUES`] values or
//! nesting deeper than [`herald_wire::yaml::MOST_DEPTH`] levels once its
//! aliases are expanded, that GitHub's reader refuses, or that is not in
//! the shape a runner reads a workflow in, is told as not read.

use herald_core::Signal;
use herald_wire::yaml::{options, why};
use lunarlight_ci::workflow::{Job, Step, Trigger, Used, Values, Workflow, WorkflowKind};
use lunarlight_yaml::Kind;

use super::mapped::{Chat, Feed, Imported, Place, Target, Told, Verdict, Wants};

pub(super) use herald_wire::yaml::MOST_BYTES;

/// The text of the workflow file at `path`, or why it is not read: larger
/// than [`MOST_BYTES`], read no further than one byte past it, or not
/// UTF-8.
pub(crate) async fn read(path: &std::path::Path) -> Result<Result<String, String>, String> {
    use tokio::io::AsyncReadExt as _;
    let unread = |error: std::io::Error| format!("{} could not be read: {error}", path.display());
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await
        .map_err(unread)?
        .take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(unread)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MOST_BYTES {
        return Ok(Err(format!("which is larger than {MOST_BYTES} bytes")));
    }
    Ok(String::from_utf8(bytes).map_err(|_| "which is not UTF-8".to_owned()))
}

/// The workflow files in `dir`, those named `*.yml` or `*.yaml`, in the
/// order of their names, each by its name and as [`read`] reads it.
pub(crate) async fn listed(
    dir: &std::path::Path,
) -> Result<Vec<(String, Result<String, String>)>, String> {
    let unread = |error: std::io::Error| format!("{} could not be read: {error}", dir.display());
    let mut entries = tokio::fs::read_dir(dir).await.map_err(unread)?;
    let mut paths = Vec::new();
    while let Some(entry) = entries.next_entry().await.map_err(unread)? {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "yml" || extension == "yaml")
        {
            paths.push(path);
        }
    }
    paths.sort();
    let mut files = Vec::new();
    for path in &paths {
        files.push((file_name(path), read(path).await?));
    }
    Ok(files)
}

/// The name of the file at `path`.
pub(super) fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The announcing actions herald knows, by `owner/repo` in lowercase, and
/// the chat each posts to.
const ANNOUNCERS: [(&str, Chat); 11] = [
    ("slackapi/slack-github-action", Chat::Slack),
    ("rtcamp/action-slack-notify", Chat::Slack),
    ("8398a7/action-slack", Chat::Slack),
    ("ilshidur/action-discord", Chat::Discord),
    ("sarisia/actions-status-discord", Chat::Discord),
    ("tsickert/discord-webhook", Chat::Discord),
    ("sethcohen/github-releases-to-discord", Chat::Discord),
    ("appleboy/discord-action", Chat::Discord),
    ("skitionek/notify-microsoft-teams", Chat::Teams),
    ("jdcargile/ms-teams-notification", Chat::Teams),
    ("aliencube/microsoft-teams-actions", Chat::Teams),
];

/// Why an action's step is not mapped where herald does not know it.
const UNKNOWN: &str = "it is no announcing action herald knows";

/// Why a schedule or a manual start has no equivalent.
const STARTED: &str =
    "herald announces what happened at the forge, not a schedule or a manual start";

/// Why a workflow file is not read.
#[derive(Debug)]
pub(crate) enum Unread {
    /// Its YAML is refused, as [`why`] words it.
    Yaml(String),
    /// It is not in the shape a runner reads a workflow in, so no runner
    /// runs it.
    Shape(String),
}

impl Unread {
    /// Why, as told.
    pub(crate) fn why(&self) -> &str {
        match self {
            Self::Yaml(why) | Self::Shape(why) => why,
        }
    }
}

/// The workflow `text` holds, read within herald's bounds as GitHub's
/// reader reads it; none where it is empty.
///
/// # Errors
///
/// Why it is not read.
pub(crate) fn workflow(text: &str) -> Result<Option<Workflow>, Unread> {
    match Workflow::read(text, &options()) {
        Ok(workflow) => Ok(Some(workflow)),
        Err(error) => match error.reason() {
            WorkflowKind::Yaml(Kind::Empty) => Ok(None),
            WorkflowKind::Yaml(kind) => Err(Unread::Yaml(why(kind, &error))),
            _ => Err(Unread::Shape(format!("which is not a workflow ({error})"))),
        },
    }
}

/// The secret `value` reads, as `${{ secrets.NAME }}` writes it.
fn secret_of(value: &str) -> Option<String> {
    let text = value.trim();
    let inner = text.strip_prefix("${{")?.strip_suffix("}}")?.trim();
    let name = inner.strip_prefix("secrets.")?;
    name.chars()
        .all(|one| one.is_ascii_alphanumeric() || one == '_')
        .then(|| name.to_owned())
}

/// What a workflow's triggers take, each told under `origin`.
fn wanted(triggers: &[Trigger], origin: &str, imported: &mut Imported) -> Wants {
    let mut wants = Wants::default();
    for trigger in triggers {
        let name = trigger.event();
        let get = |key: &str| trigger.filter(key);
        let strings = |key: &str| get(key).map(<[String]>::to_vec).unwrap_or_default();
        let verdict = match name {
            "release" => mapped(&mut wants, Signal::Release),
            "pull_request" | "pull_request_target" => mapped(&mut wants, Signal::PullRequest),
            "issues" => mapped(&mut wants, Signal::Issue),
            "deployment" | "deployment_status" => mapped(&mut wants, Signal::Deployment),
            "registry_package" => mapped(&mut wants, Signal::Package),
            "push" => {
                let tags = get("tags").is_some() || get("tags-ignore").is_some();
                let branches = get("branches").is_some() || get("branches-ignore").is_some();
                match (tags, branches) {
                    (true, false) => mapped(&mut wants, Signal::Tag),
                    (false, true) => Verdict::Unmapped("herald announces no pushes".to_owned()),
                    _ => {
                        wants.signals.insert(Signal::Tag);
                        Verdict::Partly(
                            "a tag's push is announced; a branch's push has no equivalent"
                                .to_owned(),
                        )
                    }
                }
            }
            "workflow_run" => {
                wants.signals.insert(Signal::Run);
                wants.runs.workflows = strings("workflows");
                wants.runs.branches = strings("branches");
                Verdict::Mapped
            }
            "schedule" | "workflow_dispatch" | "repository_dispatch" => {
                Verdict::Unmapped(STARTED.to_owned())
            }
            _ => Verdict::Unread,
        };
        imported.tell(Told::of(origin, &format!("on {name}"), verdict));
    }
    wants
}

/// `signal` taken by `wants`: mapped.
fn mapped(wants: &mut Wants, signal: Signal) -> Verdict {
    wants.signals.insert(signal);
    Verdict::Mapped
}

/// The chat the action `uses` names posts to, where herald knows it.
fn announcer(uses: &str) -> Option<Chat> {
    let named = uses
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    ANNOUNCERS
        .iter()
        .find(|(known, _)| named == *known || named.starts_with(&format!("{known}/")))
        .map(|(_, chat)| chat.clone())
}

/// What the file `name`, whose text is `text`, announced, for `target`.
fn file(name: &str, text: &str, target: &Target, imported: &mut Imported) {
    let workflow = match workflow(text) {
        Err(refused) => {
            unread(name, refused.why(), imported);
            return;
        }
        Ok(None) => {
            imported.tell(Told::of(name, "the file, which is empty", Verdict::Unread));
            return;
        }
        Ok(Some(workflow)) => workflow,
    };
    let wants = wanted(workflow.triggers(), name, imported);
    let mut unknown: Vec<&str> = Vec::new();
    for job in workflow.jobs() {
        for (index, step) in job.steps().iter().enumerate() {
            let Some(uses) = step.uses().map(Used::text) else {
                continue;
            };
            let Some(chat) = announcer(uses) else {
                if !unknown.contains(&uses) {
                    unknown.push(uses);
                    imported.tell(Told::of(name, uses, Verdict::Unmapped(UNKNOWN.to_owned())));
                }
                continue;
            };
            let origin = format!("{name} job {} step {}", job.id(), index + 1);
            step_feed(
                &Announcing {
                    origin,
                    uses,
                    chat,
                    step,
                    job,
                    workflow: &workflow,
                },
                (target, &wants),
                imported,
            );
        }
    }
}

/// One announcing step, where it is, and what holds it.
struct Announcing<'y> {
    origin: String,
    uses: &'y str,
    chat: Chat,
    step: &'y Step,
    job: &'y Job,
    workflow: &'y Workflow,
}

impl Announcing<'_> {
    /// Whether it or its job runs only on an `if:` condition.
    fn conditioned(&self) -> bool {
        self.step.condition().is_some() || self.job.condition().is_some()
    }
}

/// The first name of `values` that holds `part`, and its value.
fn keyed<'y>(values: &'y Values, part: &str) -> Option<(&'y str, &'y str)> {
    values
        .entries()
        .iter()
        .find(|entry| entry.name().to_ascii_lowercase().contains(part))
        .map(|entry| (entry.name(), entry.value()))
}

/// Where `step` posts, the key that names it, and the secret it reads
/// there: the first of its `with`, its `env`, its job's `env` and its
/// workflow's `env` naming a webhook, or a token beside a channel's id.
fn placed<'y>(step: &Announcing<'y>) -> Option<(Place, &'y str, Option<String>)> {
    [
        step.step.with(),
        step.step.env(),
        step.job.env(),
        step.workflow.env(),
    ]
    .into_iter()
    .flatten()
    .find_map(|table| {
        if let Some((key, value)) = keyed(table, "webhook") {
            let secret = secret_of(value);
            let key_of = secret.clone().unwrap_or_else(|| step.origin.clone());
            return Some((
                Place {
                    chat: step.chat.clone(),
                    bot: None,
                    secret: secret.clone(),
                    key: key_of,
                },
                key,
                secret,
            ));
        }
        let (key, value) = keyed(table, "token")?;
        let (_, channel) = keyed(table, "channel")?;
        let secret = secret_of(value);
        let place = Place {
            chat: step.chat.clone(),
            bot: Some(channel.to_owned()),
            secret: secret.clone(),
            key: format!("bot {}", step.chat.kind()),
        };
        Some((place, key, secret))
    })
}

/// The feed of `step`, taking `wants` of `target`, each part told.
fn step_feed(step: &Announcing<'_>, (target, wants): (&Target, &Wants), imported: &mut Imported) {
    let origin = step.origin.as_str();
    let Some((place, key, secret)) = placed(step) else {
        imported.tell(Told::of(
            origin,
            step.uses,
            Verdict::Unmapped(
                "it names neither a webhook nor a bot token with a channel's id".to_owned(),
            ),
        ));
        return;
    };
    let mut left = Vec::new();
    if secret.is_none() {
        left.push(format!("its {key} is not read from a secret, so the destination names one of its own; store the value there"));
    }
    if step.conditioned() {
        left.push("its if: condition is not read".to_owned());
    }
    if wants.signals.is_empty() {
        imported.tell(Told::of(
            origin,
            step.uses,
            Verdict::Unmapped("nothing its workflow runs on has an equivalent".to_owned()),
        ));
        return;
    }
    let verdict = if left.is_empty() {
        Verdict::Mapped
    } else {
        Verdict::Partly(left.join("; "))
    };
    imported.tell(Told::of(origin, step.uses, verdict));
    imported.feeds.push(Feed {
        origin: origin.to_owned(),
        target: target.clone(),
        place,
        wants: wants.clone(),
    });
}

/// What the workflow `files`, each by name and text, announced for
/// `target`.
pub(super) fn imported(files: &[(String, Result<String, String>)], target: &Target) -> Imported {
    let mut imported = Imported::default();
    for (name, read) in files {
        match read {
            Ok(text) => file(name, text, target, &mut imported),
            Err(why) => unread(name, why, &mut imported),
        }
    }
    imported
}

/// Tells the file `name` as not read, for `why`.
fn unread(name: &str, why: &str, imported: &mut Imported) {
    imported.tell(Told::of(name, &format!("the file, {why}"), Verdict::Unread));
}

#[cfg(test)]
mod tests;
