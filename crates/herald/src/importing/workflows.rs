//! `herald import workflows`: the release-announcing steps of a forge's
//! workflow files, each known announcing action recognised by its `uses:`
//! at any ref, the secret its webhook or token is read from kept by its
//! name, and what the workflow runs on mapped (ADR-0097 decision 1). A
//! file is read no further than [`MOST_BYTES`], and told as not read where
//! it is larger or not UTF-8; its events are counted
//! before it is loaded, each alias as the node it names, and one holding
//! more than [`MOST_VALUES`] values or nesting deeper than [`MOST_DEPTH`]
//! levels once its aliases are expanded is told as not read.

use std::collections::HashMap;

use herald_core::Signal;
use yaml_rust2::parser::{MarkedEventReceiver, Parser};
use yaml_rust2::scanner::Marker;
use yaml_rust2::{Event, Yaml, YamlLoader};

use super::mapped::{Chat, Feed, Imported, Place, Target, Told, Verdict, Wants};

/// The most bytes of a workflow file read.
pub(super) const MOST_BYTES: u64 = 1_048_576;

/// The most values a workflow file holds once its aliases are expanded.
const MOST_VALUES: usize = 100_000;

/// The deepest a workflow file's tables and lists nest once its aliases are
/// expanded.
const MOST_DEPTH: usize = 64;

/// How many values a node holds once its aliases are expanded, and how many
/// levels of tables and lists it spans.
#[derive(Clone, Copy, Default)]
struct Spread {
    values: usize,
    levels: usize,
}

/// A table or a list open while a workflow file is scanned: its anchor, the
/// values held before it, and the deepest level reached inside it.
#[derive(Default)]
struct Open {
    anchor: usize,
    before: usize,
    deepest: usize,
}

/// What a workflow file's events say before it is loaded: the values held
/// so far, the tables and lists open, each anchor's spread, and why the
/// file is not loaded, where it is not.
#[derive(Default)]
struct Scanned {
    values: usize,
    open: Vec<Open>,
    anchors: HashMap<usize, Spread>,
    refused: Option<String>,
}

impl Scanned {
    /// Takes in a node of `spread` where the scan stands.
    fn reach(&mut self, spread: Spread) {
        self.values += spread.values;
        let deepest = self.open.len() + spread.levels;
        if let Some(open) = self.open.last_mut() {
            open.deepest = open.deepest.max(deepest);
        }
        if self.values > MOST_VALUES {
            self.refused = Some(format!(
                "which holds more than {MOST_VALUES} values once its aliases are expanded"
            ));
        } else if deepest > MOST_DEPTH {
            self.refused = Some(format!(
                "which nests deeper than {MOST_DEPTH} levels once its aliases are expanded"
            ));
        }
    }
}

impl MarkedEventReceiver for Scanned {
    fn on_event(&mut self, event: Event, _: Marker) {
        if self.refused.is_some() {
            return;
        }
        match event {
            Event::Alias(anchor) => {
                let spread = self.anchors.get(&anchor).copied().unwrap_or_default();
                self.reach(spread);
            }
            Event::Scalar(_, _, anchor, _) => {
                let spread = Spread {
                    values: 1,
                    levels: 0,
                };
                self.reach(spread);
                self.anchors.insert(anchor, spread);
            }
            Event::SequenceStart(anchor, _) | Event::MappingStart(anchor, _) => {
                self.reach(Spread {
                    values: 1,
                    levels: 1,
                });
                self.open.push(Open {
                    anchor,
                    before: self.values - 1,
                    deepest: self.open.len() + 1,
                });
            }
            Event::SequenceEnd | Event::MappingEnd => {
                let closed = self.open.pop().unwrap_or_default();
                if let Some(parent) = self.open.last_mut() {
                    parent.deepest = parent.deepest.max(closed.deepest);
                }
                let spread = Spread {
                    values: self.values - closed.before,
                    levels: closed.deepest - self.open.len(),
                };
                self.anchors.insert(closed.anchor, spread);
            }
            _ => {}
        }
    }
}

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

/// Why `text` is not loaded, where it is not: not YAML, or holding too many
/// values or nesting too deep once its aliases are expanded.
pub(crate) fn refused(text: &str) -> Option<String> {
    let mut scanned = Scanned::default();
    if let Err(error) = Parser::new_from_str(text).load(&mut scanned, true) {
        return Some(format!("which is not YAML ({error})"));
    }
    scanned.refused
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

/// The key `key` of `yaml`, where it is a table holding it.
fn get<'y>(yaml: &'y Yaml, key: &str) -> Option<&'y Yaml> {
    yaml.as_hash()
        .and_then(|table| table.get(&Yaml::String(key.to_owned())))
}

/// The strings `yaml` holds: itself, or each of its list's.
fn strings(yaml: Option<&Yaml>) -> Vec<String> {
    match yaml {
        Some(Yaml::String(one)) => vec![one.clone()],
        Some(Yaml::Array(many)) => many
            .iter()
            .filter_map(Yaml::as_str)
            .map(ToOwned::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// The secret `value` reads, as `${{ secrets.NAME }}` writes it.
fn secret_of(value: &Yaml) -> Option<String> {
    let text = value.as_str()?.trim();
    let inner = text.strip_prefix("${{")?.strip_suffix("}}")?.trim();
    let name = inner.strip_prefix("secrets.")?;
    name.chars()
        .all(|one| one.is_ascii_alphanumeric() || one == '_')
        .then(|| name.to_owned())
}

/// The triggers of a workflow's `on`, by name, each with its filters.
fn triggers(on: Option<&Yaml>) -> Vec<(String, Option<&Yaml>)> {
    match on {
        Some(Yaml::String(one)) => vec![(one.clone(), None)],
        Some(Yaml::Array(many)) => many
            .iter()
            .filter_map(Yaml::as_str)
            .map(|one| (one.to_owned(), None))
            .collect(),
        Some(Yaml::Hash(table)) => table
            .iter()
            .filter_map(|(name, filters)| {
                name.as_str().map(|name| (name.to_owned(), Some(filters)))
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// What a workflow's triggers take, each told under `origin`.
fn wanted(on: Option<&Yaml>, origin: &str, imported: &mut Imported) -> Wants {
    let mut wants = Wants::default();
    for (name, filters) in triggers(on) {
        let filters = filters.unwrap_or(&Yaml::Null);
        let verdict = match name.as_str() {
            "release" => mapped(&mut wants, Signal::Release),
            "pull_request" | "pull_request_target" => mapped(&mut wants, Signal::PullRequest),
            "issues" => mapped(&mut wants, Signal::Issue),
            "registry_package" => mapped(&mut wants, Signal::Package),
            "push" => {
                let tags = get(filters, "tags").is_some() || get(filters, "tags-ignore").is_some();
                let branches =
                    get(filters, "branches").is_some() || get(filters, "branches-ignore").is_some();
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
                wants.runs.workflows = strings(get(filters, "workflows"));
                wants.runs.branches = strings(get(filters, "branches"));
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
    if let Some(why) = refused(text) {
        unread(name, &why, imported);
        return;
    }
    let documents = YamlLoader::load_from_str(text).unwrap_or_default();
    let Some(workflow) = documents.first() else {
        imported.tell(Told::of(name, "the file, which is empty", Verdict::Unread));
        return;
    };
    let on = get(workflow, "on").or_else(|| {
        workflow
            .as_hash()
            .and_then(|table| table.get(&Yaml::Boolean(true)))
    });
    let wants = wanted(on, name, imported);
    let jobs = get(workflow, "jobs").and_then(Yaml::as_hash);
    let mut unknown: Vec<String> = Vec::new();
    for (job_name, job) in jobs.into_iter().flatten() {
        let job_name = job_name.as_str().unwrap_or_default();
        let steps = get(job, "steps").and_then(Yaml::as_vec);
        for (index, step) in steps.into_iter().flatten().enumerate() {
            let Some(uses) = get(step, "uses").and_then(Yaml::as_str) else {
                continue;
            };
            let Some(chat) = announcer(uses) else {
                if !unknown.iter().any(|seen| seen == uses) {
                    unknown.push(uses.to_owned());
                    imported.tell(Told::of(name, uses, Verdict::Unmapped(UNKNOWN.to_owned())));
                }
                continue;
            };
            let origin = format!("{name} job {job_name} step {}", index + 1);
            let conditioned = get(step, "if").is_some() || get(job, "if").is_some();
            step_feed(
                &Step {
                    origin,
                    uses,
                    chat,
                    yaml: step,
                    job,
                    workflow,
                    conditioned,
                },
                (target, &wants),
                imported,
            );
        }
    }
}

/// One announcing step, where it is, and what holds it.
struct Step<'y> {
    origin: String,
    uses: &'y str,
    chat: Chat,
    yaml: &'y Yaml,
    job: &'y Yaml,
    workflow: &'y Yaml,
    conditioned: bool,
}

/// The first key of `table` whose name holds `part`, and its value.
fn keyed<'y>(table: &'y Yaml, part: &str) -> Option<(&'y str, &'y Yaml)> {
    table.as_hash()?.iter().find_map(|(key, value)| {
        let key = key.as_str()?;
        key.to_ascii_lowercase()
            .contains(part)
            .then_some((key, value))
    })
}

/// Where `step` posts, the key that names it, and the secret it reads
/// there: the first of its `with`, its `env`, its job's `env` and its
/// workflow's `env` naming a webhook, or a token beside a channel's id.
fn placed<'y>(step: &Step<'y>) -> Option<(Place, &'y str, Option<String>)> {
    [
        get(step.yaml, "with"),
        get(step.yaml, "env"),
        get(step.job, "env"),
        get(step.workflow, "env"),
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
        let channel = keyed(table, "channel").and_then(|(_, channel)| channel.as_str())?;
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
fn step_feed(step: &Step<'_>, (target, wants): (&Target, &Wants), imported: &mut Imported) {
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
    if step.conditioned {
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
