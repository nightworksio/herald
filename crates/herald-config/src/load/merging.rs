//! The merge queues (ADR-0087): each naming a forge's source, a repository
//! of it and a branch no other table names, refused where a key cannot
//! hold or holds nothing for who runs it.

use std::collections::BTreeMap;
use std::ops::Range;

use herald_core::SourceName;
use herald_core::merging::{Enter, Message, Rule, Runs, SKEW, UPDATE_WAIT, WAIT, Write};
use herald_core::{Areas, Zoning};
use herald_kinds::{MergeAsked, Source};

use super::presets::Part;
use super::{Loader, Value, list};
use crate::merging::{MergeQueue, MergeQueueFile};

/// Why a blank branch is refused.
const BRANCHLESS: &str = "give the base branch the queue merges into, such as branch = \"main\"";

/// Why a blank gesture is refused.
const UNENTERED: &str = "a pull request is queued by a label, or a comment whose whole body is a command, that is not blank, by a chat gesture, or by a rule; such as enter = { label = \"herald:merge\" } or enter = [{ label = \"herald:merge\" }, { chat = true }]";

/// Why a gesture given twice is refused.
const TWICE: &str =
    "enter names each gesture once, and each rule by its own name; remove the one given twice";

/// Why `rule_lost` without a rule is refused.
const UNRULED_RULE_LOST: &str = "rule_lost says what herald does with a pull request a rule entered once the rule no longer holds for its head, and enter names no rule; give a rule, or remove rule_lost";

/// Why `rule_lost` beside `runs = "herald"` is refused.
const UNFORGED_RULE_LOST: &str = "rule_lost says what herald does with a pull request a rule entered and herald handed to the forge's queue, and with runs = \"herald\" a rule that stops holding takes the pull request out of herald's own queue; give runs = \"forge\", or remove rule_lost";

/// Why a check named blank is refused.
const UNNAMED_CHECK: &str = "a check is named as the forge shows it, not blank";

/// Why `retries` naming no check is refused.
const UNRETRIED: &str =
    "retries names the checks it re-runs, such as retries = { checks = [\"test\"], times = 2 }";

/// Why `message = "pull"` beside another method is refused.
const UNMESSAGED: &str = "message = \"pull\" sets the commit message of a merge or a squash alone; give method = \"merge\" or \"squash\", or remove message";

/// Why `role_lost` beside `runs = "herald"` is refused.
const UNFORGED_ROLE_LOST: &str = "role_lost says what herald does with a pull request it handed to the forge's queue, and with runs = \"herald\" herald hands none over; give runs = \"forge\", or remove role_lost";
/// The keys that shape herald's own queue alone, unread where the forge
/// runs it.
const HERALD_ONLY: [&str; 6] = [
    "may_fail",
    "wait",
    "retries",
    "updated",
    "signer",
    "update_wait",
];

/// The names of `sources` a merge queue may name.
fn forges(sources: &BTreeMap<SourceName, Source>) -> Vec<&str> {
    let asked = MergeAsked {
        repository: None,
        method: None,
        retries: false,
        write: None,
    };
    sources
        .iter()
        .filter(|(_, source)| source.merging(&asked).is_some())
        .map(|(name, _)| name.as_str())
        .collect()
}

/// Whether `enter` names a label or a command that is blank, or turns
/// the chat gesture off.
fn blank(enter: &Enter) -> bool {
    match enter {
        Enter::Label(text) | Enter::Comment(text) => text.trim().is_empty(),
        Enter::Chat(on) => !on,
        Enter::Rule(_) => false,
    }
}

/// Whether `enters` names a gesture twice, or two rules by one name.
fn twice(enters: &[Enter]) -> bool {
    enters.iter().enumerate().any(|(at, enter)| {
        enters.iter().skip(at + 1).any(|other| {
            other == enter
                || matches!((enter, other), (Enter::Rule(one), Enter::Rule(two)) if one.name == two.name)
        })
    })
}

/// The keys of herald's own queue `file` gives.
fn herald_keys(file: &MergeQueueFile) -> Vec<&'static str> {
    let given = [
        !file.may_fail.is_empty(),
        file.wait.is_some(),
        file.retries.is_some(),
        file.updated.is_some(),
        file.signer.is_some(),
        file.update_wait.is_some(),
    ];
    HERALD_ONLY
        .into_iter()
        .zip(given)
        .filter_map(|(key, given)| given.then_some(key))
        .collect()
}

/// The merge queues a config writes, by name, with where each is written
/// and the names of those it keeps off.
pub(super) struct Queues {
    /// Each queue, by name.
    pub(super) named: BTreeMap<String, MergeQueue>,
    /// Where each queue is written, by name.
    pub(super) spans: BTreeMap<String, Range<usize>>,
    /// The name of each queue kept off.
    pub(super) off: Vec<String>,
}

impl Loader<'_> {
    /// The merge queues `value` gives, and then each of `expanded`, each
    /// on a source of `sources`, with where each is written and the names
    /// of those kept off.
    pub(super) fn merge_queues(
        &mut self,
        value: Option<Value<'_>>,
        expanded: Vec<Part<'_>>,
        sources: &BTreeMap<SourceName, Source>,
    ) -> Queues {
        let mut queues = BTreeMap::new();
        let mut spans = BTreeMap::new();
        let mut off = Vec::new();
        let mut branches: BTreeMap<(String, String, String), String> = BTreeMap::new();
        for (path, name, value) in self.sectioned(value, "merge_queues", expanded) {
            let span = value.span();
            let Some(file) = self.typed::<MergeQueueFile>(value, &path) else {
                continue;
            };
            let kept_off = file.off;
            let Some(queue) = self.merge_queue(file, (&path, &span), sources) else {
                continue;
            };
            let merged = (
                queue.forge.api.clone(),
                queue.forge.repository.clone(),
                queue.branch.clone(),
            );
            if let Some(other) = branches.insert(merged, name.clone()) {
                self.error(
                    &span,
                    &format!("{path}.branch"),
                    format!(
                        "the queue {other} merges into {} of {} already; give one table per branch",
                        queue.branch, queue.forge.repository
                    ),
                );
                continue;
            }
            if kept_off {
                off.push(name.clone());
            }
            spans.insert(name.clone(), span);
            queues.insert(name, queue);
        }
        Queues {
            named: queues,
            spans,
            off,
        }
    }

    /// Each key of the merge queue `file` at `path` its `runs` leaves
    /// unread or refuses.
    fn ran(&mut self, file: &MergeQueueFile, runs: Runs, (path, span): (&str, &Range<usize>)) {
        let at = |key: &str| format!("{path}.{key}");
        let unread = if runs == Runs::Forge {
            herald_keys(file)
        } else {
            Vec::new()
        };
        for key in unread {
            self.error(
                span,
                &at(key),
                format!("{key} shapes herald's own queue, and with runs = \"forge\" the forge proves each pull request; give runs = \"herald\", or remove {key}"),
            );
        }
        if runs == Runs::Herald && file.role_lost.is_some() {
            self.error(span, &at("role_lost"), UNFORGED_ROLE_LOST);
        }
        if runs == Runs::Herald && file.rule_lost.is_some() {
            self.error(span, &at("rule_lost"), UNFORGED_RULE_LOST);
        }
    }

    /// Whether the checks, message and write credential `file` at `path`
    /// names hold.
    fn checked(&mut self, file: &MergeQueueFile, (path, span): (&str, &Range<usize>)) {
        let at = |key: &str| format!("{path}.{key}");
        let retried = file
            .retries
            .as_ref()
            .map_or(&[][..], |retries| &retries.checks);
        for (key, checks) in [
            ("may_fail", &file.may_fail[..]),
            ("retries.checks", retried),
        ] {
            if checks.iter().any(|check| check.trim().is_empty()) {
                self.error(span, &at(key), UNNAMED_CHECK);
            }
        }
        if file.retries.is_some() && retried.is_empty() {
            self.error(span, &at("retries.checks"), UNRETRIED);
        }
        if file.message == Some(Message::Pull)
            && file.method.is_some_and(|method| !method.messaged())
        {
            self.error(span, &at("message"), UNMESSAGED);
        }
        if let Some(Err(why)) = file.write.as_ref().map(Write::check) {
            self.error(span, &at("write"), why);
        }
    }

    /// The gestures `file` at `path` enters a pull request by, where none
    /// is blank or given twice, and its `rule_lost` only beside a rule.
    fn entering(
        &mut self,
        file: &MergeQueueFile,
        (path, span): (&str, &Range<usize>),
    ) -> Vec<Enter> {
        let at = |key: &str| format!("{path}.{key}");
        let enter = file.enter.clone().unwrap_or_default().0;
        if enter.is_empty() || enter.iter().any(blank) {
            self.error(span, &at("enter"), UNENTERED);
        }
        if twice(&enter) {
            self.error(span, &at("enter"), TWICE);
        }
        let ruled = enter.iter().any(|enter| matches!(enter, Enter::Rule(_)));
        if file.rule_lost.is_some() && !ruled {
            self.error(span, &at("rule_lost"), UNRULED_RULE_LOST);
        }
        enter
    }

    /// `enter` at `path`, each rule's areas read from `areas`, the source's.
    fn zoned(
        &mut self,
        enter: Vec<Enter>,
        areas: Option<&Areas>,
        (path, span): (&str, &Range<usize>),
    ) -> Vec<Enter> {
        let mut entering = Vec::with_capacity(enter.len());
        for enter in enter {
            entering.push(match enter {
                Enter::Rule(rule) => match Rule::zoned(*rule, areas) {
                    Ok(rule) => Enter::Rule(Box::new(rule)),
                    Err(why) => {
                        self.error(span, &format!("{path}.enter"), why);
                        continue;
                    }
                },
                other => other,
            });
        }
        entering
    }

    /// The merge queue `file` at `path`, where each of its keys holds.
    fn merge_queue(
        &mut self,
        file: MergeQueueFile,
        (path, span): (&str, &Range<usize>),
        sources: &BTreeMap<SourceName, Source>,
    ) -> Option<MergeQueue> {
        let errors = self.errors.len();
        let at = |key: &str| format!("{path}.{key}");
        let runs = file.runs.unwrap_or_default();
        self.ran(&file, runs, (path, span));
        if file.branch.trim().is_empty() {
            self.error(span, &at("branch"), BRANCHLESS);
        }
        let enter = self.entering(&file, (path, span));
        self.checked(&file, (path, span));
        let name = SourceName::new(file.source.get_ref());
        let asked = MergeAsked {
            repository: file.repository.as_deref(),
            method: file.method,
            retries: file.retries.is_some(),
            write: file.write.as_ref(),
        };
        let forge = match sources.get(&name).map(|source| source.merging(&asked)) {
            Some(Some(Ok(forge))) => forge,
            Some(Some(Err(unmerged))) => {
                self.error(span, &at(unmerged.key), unmerged.why);
                return None;
            }
            given => {
                let why = if given.is_some() {
                    "is no source of kind \"github\", \"gitlab\" or \"forgejo\""
                } else {
                    "is no source"
                };
                self.error(
                    &file.source.span(),
                    &at("source"),
                    format!(
                        "\"{}\" {why}; the sources a merge queue may name are {}",
                        name.as_str(),
                        list(&forges(sources))
                    ),
                );
                return None;
            }
        };
        let unsigning = |signer: &str| MergeQueue::unsigning(forge.forge, signer);
        if let Some(why) = file.signer.as_deref().and_then(unsigning) {
            self.error(span, &at("signer"), why);
        }
        let update_wait = file.update_wait.map_or(UPDATE_WAIT, |wait| wait.0);
        if let Some(why) = MergeQueue::unwaited(update_wait) {
            self.error(span, &at("update_wait"), why);
        }
        let updated = file
            .updated
            .unwrap_or_else(|| MergeQueue::updated_by_default(&forge, file.signer.as_deref()));
        let areas = sources
            .get(&name)
            .and_then(|source| source.areas(&forge.repository))
            .and_then(|zoning| match zoning {
                Zoning::Paths(areas) => Some(areas),
                Zoning::Codeowners => None,
            });
        let entering = self.zoned(enter, areas, (path, span));
        (self.errors.len() == errors).then(|| MergeQueue {
            source: name,
            forge,
            branch: file.branch,
            runs,
            enter: entering,
            least: file.least.unwrap_or_default(),
            vouches: file.vouches.unwrap_or_default(),
            skew: file.skew.map_or(SKEW, |skew| skew.0),
            updated,
            signer: file.signer,
            update_wait,
            method: file.method,
            message: file.message.unwrap_or_default(),
            may_fail: file.may_fail,
            wait: file.wait.map_or(WAIT, |wait| wait.0),
            retries: file.retries,
            applied_by: file.applied_by.unwrap_or_default(),
            role_lost: file.role_lost.unwrap_or_default(),
            rule_lost: file.rule_lost.unwrap_or_default(),
            write: file.write,
        })
    }
}

#[cfg(test)]
mod tests;
