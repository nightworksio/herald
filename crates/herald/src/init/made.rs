//! Whether a workflow of the repository makes a release with the run's own
//! token, read from its workflow files as files, so a first run defaults
//! to the trigger that announces it (ADR-0091 decisions 3 and 5). Each
//! step that makes a release is known by [`ACTIONS`] or [`COMMANDS`]. The
//! refs they name an action at are read too, so `herald doctor --online`
//! judges herald's Action at each (ADR-0117).

use std::collections::HashMap;
use std::path::Path;

use herald_wire::yaml::refused;
use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser};
use yaml_rust2::scanner::{Marker, TScalarStyle};

use super::workflow::Ci;
use crate::importing::workflows::listed;

/// How an action reads the token it makes a release with.
#[derive(Debug, Clone, Copy)]
enum Given {
    /// The action's input of this name, the run's own token where the step
    /// gives none, as the action's own default is.
    Input(&'static str),
    /// The first of these environment variables that the step, its job or
    /// its workflow sets.
    Env(&'static [&'static str]),
}

/// How a command reads the token it makes a release with.
#[derive(Debug, Clone, Copy)]
enum Reads {
    /// The first of these environment variables that the step, its job or
    /// its workflow sets.
    Env(&'static [&'static str]),
    /// The token the command's own text names, or an environment variable
    /// it reads there.
    Text,
}

/// An action that makes a release: by `owner/repo`, the token it reads,
/// and the input whose value holds the word where it makes one only so.
struct Action {
    uses: &'static str,
    given: Given,
    making: Option<(&'static str, &'static str)>,
}

/// A command in a step's `run` that makes a release: its name as said, the
/// words it begins with, whether it makes one only by writing to the
/// releases endpoint, and the token it reads.
struct Command {
    named: &'static str,
    words: &'static [&'static str],
    endpoint: bool,
    reads: Reads,
}

/// The variables the GitHub CLI reads its token from, in its order.
const GH: &[&str] = &["GH_TOKEN", "GITHUB_TOKEN"];

/// The actions known to make a release.
const ACTIONS: [Action; 7] = [
    Action {
        uses: "softprops/action-gh-release",
        given: Given::Input("token"),
        making: None,
    },
    Action {
        uses: "ncipollo/release-action",
        given: Given::Input("token"),
        making: None,
    },
    Action {
        uses: "googleapis/release-please-action",
        given: Given::Input("token"),
        making: None,
    },
    Action {
        uses: "actions/github-script",
        given: Given::Input("github-token"),
        making: Some(("script", "createRelease")),
    },
    Action {
        uses: "actions/create-release",
        given: Given::Env(&["GITHUB_TOKEN"]),
        making: None,
    },
    Action {
        uses: "goreleaser/goreleaser-action",
        given: Given::Env(&["GITHUB_TOKEN"]),
        making: Some(("args", "release")),
    },
    Action {
        uses: "actions/forgejo-release",
        given: Given::Input("token"),
        making: Some(("direction", "upload")),
    },
];

/// The commands known to make a release.
const COMMANDS: [Command; 4] = [
    Command {
        named: "gh release create",
        words: &["gh", "release", "create"],
        endpoint: false,
        reads: Reads::Env(GH),
    },
    Command {
        named: "gh api",
        words: &["gh", "api"],
        endpoint: true,
        reads: Reads::Env(GH),
    },
    Command {
        named: "curl",
        words: &["curl"],
        endpoint: true,
        reads: Reads::Text,
    },
    Command {
        named: "semantic-release",
        words: &["semantic-release"],
        endpoint: false,
        reads: Reads::Env(GH),
    },
];

/// The path that ends the endpoint a release is made at.
const ENDPOINT: &str = "/releases";

/// The arguments by which `gh api` or `curl` write, where no `GET` is
/// asked.
const WRITES: [&str; 11] = [
    "POST",
    "-f",
    "-F",
    "--field",
    "--raw-field",
    "--input",
    "-d",
    "--data",
    "--data-raw",
    "--data-binary",
    "--json",
];

/// The expressions that name the run's own token, in lowercase.
const OWN: [&str; 2] = ["github.token", "secrets.github_token"];

/// The token a step makes a release with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    /// The run's own.
    Own,
    /// Another, or none init can read, as said.
    Other(String),
}

impl Token {
    /// It, as said.
    fn said(&self) -> &str {
        match self {
            Self::Own => "the run's own token",
            Self::Other(token) => token,
        }
    }
}

/// A step that makes a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Making {
    /// The workflow's file, under its directory.
    pub(crate) file: String,
    /// The line it makes the release on.
    pub(crate) line: usize,
    /// The job it is in.
    pub(crate) job: String,
    /// What makes it, as said.
    pub(crate) named: String,
    /// The token it is made with.
    pub(crate) token: Token,
}

impl Making {
    /// Where it is, as `file:line` under `dir`.
    pub(crate) fn at(&self, dir: &str) -> String {
        format!("{dir}/{}:{}", self.file, self.line)
    }
}

/// What the workflows say of the releases they make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Detected {
    /// None makes a release a known step makes.
    Unmade,
    /// A step makes a release with the run's own token.
    Own(Making),
    /// Whether a release they make starts a workflow is not known: the step
    /// that makes it, where one is read, and why.
    Unsure {
        /// The step.
        making: Option<Making>,
        /// Why, as said.
        why: String,
    },
}

impl Detected {
    /// The step that makes a release, where one is read.
    pub(crate) const fn making(&self) -> Option<&Making> {
        match self {
            Self::Own(making)
            | Self::Unsure {
                making: Some(making),
                ..
            } => Some(making),
            _ => None,
        }
    }
}

/// What the workflows `ci` runs in `directory` say of the releases they
/// make: on GitHub, one made with the run's own token starts no workflow
/// (<https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow>);
/// Forgejo documents no such rule, so whether a release made there starts
/// one is not known.
pub(crate) async fn detected(ci: Ci, directory: &Path) -> Detected {
    let dir = ci.directory();
    let path = directory.join(dir);
    if !path.is_dir() {
        return Detected::Unmade;
    }
    let files = match listed(&path).await {
        Ok(files) => files,
        Err(why) => {
            return Detected::Unsure {
                making: None,
                why: format!("{why}, so it is not known whether a workflow makes a release"),
            };
        }
    };
    judged(ci, dir, &files)
}

/// What `files` in `dir`, each by name and as read, say on `ci`.
fn judged(ci: Ci, dir: &str, files: &[(String, Result<String, String>)]) -> Detected {
    let mut found = Vec::new();
    let mut unread = None;
    for (name, read) in files {
        let why = match read {
            Ok(text) => match refused(text) {
                None => {
                    found.extend(made(name, text));
                    continue;
                }
                Some(why) => why,
            },
            Err(why) => why.clone(),
        };
        unread.get_or_insert_with(|| {
            format!(
                "{dir}/{name} is not read, {why}, so it is not known whether it makes a release"
            )
        });
    }
    if ci == Ci::Actions
        && let Some(index) = found.iter().position(|making| making.token == Token::Own)
    {
        return Detected::Own(found.swap_remove(index));
    }
    let Some(making) = found.into_iter().next() else {
        return unread.map_or(Detected::Unmade, |why| Detected::Unsure {
            making: None,
            why,
        });
    };
    let why = match ci {
        Ci::ForgejoActions => format!(
            "{} makes a release ({}) with {}, and Forgejo documents no rule on whether a release a workflow makes starts another",
            making.at(dir),
            making.named,
            making.token.said()
        ),
        Ci::Actions => format!(
            "{} makes a release ({}) with {}, a token init cannot classify",
            making.at(dir),
            making.named,
            making.token.said()
        ),
    };
    Detected::Unsure {
        making: Some(making),
        why,
    }
}

/// A value of a workflow file, with the line it begins on.
#[derive(Debug, Clone)]
struct Node {
    line: usize,
    value: Value,
}

/// What a node holds.
#[derive(Debug, Clone)]
enum Value {
    Text { text: String, literal: bool },
    Table(Vec<(String, Node)>),
    List(Vec<Node>),
}

impl Node {
    /// The value of `key`, where it is a table holding it.
    fn get(&self, key: &str) -> Option<&Self> {
        let Value::Table(entries) = &self.value else {
            return None;
        };
        entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, node)| node)
    }

    /// Its text, where it is one.
    fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Its entries, where it is a table.
    fn entries(&self) -> &[(String, Self)] {
        match &self.value {
            Value::Table(entries) => entries,
            _ => &[],
        }
    }

    /// Its items, where it is a list.
    fn items(&self) -> &[Self] {
        match &self.value {
            Value::List(items) => items,
            _ => &[],
        }
    }

    /// The line the `index`th line of its text is on: where it is a
    /// literal block, counted from the line it is marked at, its first line
    /// that is not blank; else that line.
    fn line_of(&self, index: usize) -> usize {
        match &self.value {
            Value::Text {
                text,
                literal: true,
            } => {
                let blank = text
                    .lines()
                    .take_while(|line| line.trim().is_empty())
                    .count();
                self.line + index.saturating_sub(blank)
            }
            _ => self.line,
        }
    }
}

/// A table or a list open while a workflow file is read.
enum Open {
    Table {
        line: usize,
        anchor: usize,
        entries: Vec<(String, Node)>,
        key: Option<String>,
    },
    List {
        line: usize,
        anchor: usize,
        items: Vec<Node>,
    },
}

impl Open {
    /// It closed: its anchor and its node.
    fn closed(self) -> (usize, Node) {
        match self {
            Self::Table {
                line,
                anchor,
                entries,
                ..
            } => (
                anchor,
                Node {
                    line,
                    value: Value::Table(entries),
                },
            ),
            Self::List {
                line,
                anchor,
                items,
            } => (
                anchor,
                Node {
                    line,
                    value: Value::List(items),
                },
            ),
        }
    }
}

/// A workflow file read into nodes: its first document, each anchor's
/// node, and the tables and lists open.
#[derive(Default)]
struct Tree {
    root: Option<Node>,
    anchors: HashMap<usize, Node>,
    open: Vec<Open>,
}

impl Tree {
    /// `node`, closed under `anchor`, taken into what is open.
    fn take(&mut self, anchor: usize, node: Node) {
        if anchor != 0 {
            self.anchors.insert(anchor, node.clone());
        }
        match self.open.last_mut() {
            Some(Open::Table { entries, key, .. }) => match key.take() {
                Some(name) => entries.push((name, node)),
                None => *key = Some(node.text().unwrap_or_default().to_owned()),
            },
            Some(Open::List { items, .. }) => items.push(node),
            None => {
                self.root.get_or_insert(node);
            }
        }
    }
}

impl MarkedEventReceiver for Tree {
    fn on_event(&mut self, event: Event, marker: Marker) {
        let line = marker.line();
        match event {
            Event::Scalar(text, style, anchor, _) => {
                let literal = style == TScalarStyle::Literal;
                self.take(
                    anchor,
                    Node {
                        line,
                        value: Value::Text { text, literal },
                    },
                );
            }
            Event::Alias(anchor) => {
                let node = self.anchors.get(&anchor).cloned().unwrap_or(Node {
                    line,
                    value: Value::List(Vec::new()),
                });
                self.take(0, node);
            }
            Event::MappingStart(anchor, _) => self.open.push(Open::Table {
                line,
                anchor,
                entries: Vec::new(),
                key: None,
            }),
            Event::SequenceStart(anchor, _) => self.open.push(Open::List {
                line,
                anchor,
                items: Vec::new(),
            }),
            Event::MappingEnd | Event::SequenceEnd => {
                if let Some((anchor, node)) = self.open.pop().map(Open::closed) {
                    self.take(anchor, node);
                }
            }
            _ => {}
        }
    }
}

/// The workflow `text`, where it loads.
fn loaded(text: &str) -> Option<Node> {
    let mut tree = Tree::default();
    Parser::new_from_str(text)
        .load(&mut tree, false)
        .ok()
        .and(tree.root)
}

/// The refs the workflows `ci` runs in `directory` name the action
/// `action` at, as `owner/repo`, each once in the order read; none where
/// none is read.
pub(crate) async fn pinned(ci: Ci, directory: &Path, action: &str) -> Vec<String> {
    let files = listed(&directory.join(ci.directory()))
        .await
        .unwrap_or_default();
    pins(&files, action)
}

/// The refs `files`, each by name and as read, name `action` at.
fn pins(files: &[(String, Result<String, String>)], action: &str) -> Vec<String> {
    let action = action.to_ascii_lowercase();
    let mut found = Vec::new();
    for text in files.iter().filter_map(|(_, read)| read.as_ref().ok()) {
        if refused(text).is_some() {
            continue;
        }
        let Some(workflow) = loaded(text) else {
            continue;
        };
        for (_, job) in workflow.get("jobs").map(Node::entries).unwrap_or_default() {
            for step in job.get("steps").map(Node::items).unwrap_or_default() {
                let Some((named, reference)) = step
                    .get("uses")
                    .and_then(Node::text)
                    .and_then(|uses| uses.split_once('@'))
                else {
                    continue;
                };
                let reference = reference.trim().to_owned();
                if action_named(named) == action
                    && !reference.is_empty()
                    && !found.contains(&reference)
                {
                    found.push(reference);
                }
            }
        }
    }
    found
}

/// Each step of the workflow `name`, whose text is `text` and loads, that
/// makes a release.
fn made(name: &str, text: &str) -> Vec<Making> {
    let Some(workflow) = loaded(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (job_name, job) in workflow.get("jobs").map(Node::entries).unwrap_or_default() {
        for step in job.get("steps").map(Node::items).unwrap_or_default() {
            let envs = [step.get("env"), job.get("env"), workflow.get("env")];
            let making = step
                .get("uses")
                .and_then(|uses| acted(uses, step, &envs))
                .or_else(|| step.get("run").and_then(|run| commanded(run, &envs)));
            if let Some((line, named, token)) = making {
                found.push(Making {
                    file: name.to_owned(),
                    line,
                    job: job_name.clone(),
                    named,
                    token,
                });
            }
        }
    }
    found
}

/// The line, the action and the token of `step`, whose `uses` is `uses`,
/// where it is a known action that makes a release.
fn acted(uses: &Node, step: &Node, envs: &[Option<&Node>]) -> Option<(usize, String, Token)> {
    let named = action_named(uses.text()?);
    let action = ACTIONS
        .iter()
        .find(|action| named == action.uses || named.starts_with(&format!("{}/", action.uses)))?;
    let with = step.get("with");
    if let Some((input, word)) = action.making {
        let holds = with
            .and_then(|with| with.get(input))
            .and_then(Node::text)
            .is_some_and(|value| value.contains(word));
        if !holds {
            return None;
        }
    }
    let token = match action.given {
        Given::Input(input) => with
            .and_then(|with| with.get(input))
            .and_then(Node::text)
            .map_or(Token::Own, classified),
        Given::Env(vars) => from_env(vars, envs),
    };
    Some((uses.line, action.uses.to_owned(), token))
}

/// The `owner/repo[/path]` an action's `uses` names, in lowercase, by
/// itself or by its URL.
fn action_named(uses: &str) -> String {
    let named = uses
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match named.split_once("://") {
        Some((_, rest)) => rest
            .split_once('/')
            .map(|(_, path)| path.to_owned())
            .unwrap_or_default(),
        None => named,
    }
}

/// The line, the command and the token of the first command in `run` that
/// makes a release.
fn commanded(run: &Node, envs: &[Option<&Node>]) -> Option<(usize, String, Token)> {
    let text = run.text()?;
    let mut lines = text.lines().enumerate();
    while let Some((index, first)) = lines.next() {
        let mut command = first.to_owned();
        while command.trim_end().ends_with('\\') {
            let Some((_, next)) = lines.next() else {
                break;
            };
            command = format!("{} {next}", command.trim_end().trim_end_matches('\\'));
        }
        let words = command
            .split_whitespace()
            .map(|word| {
                word.trim_matches(|one| matches!(one, '"' | '\'' | '$' | '(' | ')' | ';' | '`'))
            })
            .collect::<Vec<_>>();
        let Some(known) = COMMANDS.iter().find(|known| runs(known, &words)) else {
            continue;
        };
        let token = match known.reads {
            Reads::Env(vars) => from_env(vars, envs),
            Reads::Text => from_text(&command, envs),
        };
        return Some((run.line_of(index), known.named.to_owned(), token));
    }
    None
}

/// Whether `words`, a command's, run `known` so that it makes a release.
fn runs(known: &Command, words: &[&str]) -> bool {
    let started = words.windows(known.words.len()).any(|window| {
        window
            .iter()
            .zip(known.words)
            .all(|(word, known)| word.split('@').next() == Some(*known))
    });
    if !started || !known.endpoint {
        return started;
    }
    let reads = words
        .iter()
        .any(|word| *word == "GET" || word.ends_with("=GET"));
    let writes = words.iter().any(|word| {
        WRITES.contains(word) || word.ends_with("=POST") || word.starts_with("--data=")
    });
    let endpoint = words.iter().any(|word| word.ends_with(ENDPOINT));
    endpoint && writes && !reads
}

/// The token the first of `vars` set in `envs`, the step's, its job's and
/// its workflow's environment in that order, holds.
fn from_env(vars: &[&str], envs: &[Option<&Node>]) -> Token {
    vars.iter().find_map(|var| set(var, envs)).map_or_else(
        || Token::Other(format!("no {} set", vars.join(" or "))),
        classified,
    )
}

/// The value `var` is set to in the first of `envs` that sets it.
fn set<'n>(var: &str, envs: &[Option<&'n Node>]) -> Option<&'n str> {
    envs.iter()
        .flatten()
        .find_map(|env| env.get(var).and_then(Node::text))
}

/// The token `command` names: the run's own where it names it, else the
/// first environment variable it reads that `envs` sets.
fn from_text(command: &str, envs: &[Option<&Node>]) -> Token {
    if matches!(classified(command), Token::Own) {
        return Token::Own;
    }
    command
        .split('$')
        .skip(1)
        .filter_map(|after| {
            let name = after
                .trim_start_matches('{')
                .split(|one: char| !(one.is_ascii_alphanumeric() || one == '_'))
                .next()?;
            set(name, envs)
        })
        .map(classified)
        .next()
        .unwrap_or_else(|| Token::Other("no token init can read".to_owned()))
}

/// The token `value` holds: the run's own where it names it; else another,
/// said by its expression where it is one, and never by its value.
fn classified(value: &str) -> Token {
    let lower = value.to_ascii_lowercase();
    let own = OWN.iter().any(|own| {
        lower.match_indices(own).any(|(at, _)| {
            !lower[at + own.len()..]
                .starts_with(|one: char| one.is_ascii_alphanumeric() || one == '_')
        })
    });
    if own {
        return Token::Own;
    }
    let trimmed = value.trim();
    if trimmed.starts_with("${{") && trimmed.ends_with("}}") && !trimmed.contains('\n') {
        Token::Other(trimmed.to_owned())
    } else {
        Token::Other("a value written in the workflow".to_owned())
    }
}

#[cfg(test)]
mod tests;
