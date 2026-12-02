//! `herald import github-chat`: the GitHub app for Slack's or Teams'
//! subscriptions of one channel, read from pasted `/github subscribe` and
//! `/github unsubscribe` commands, parsed strictly, or from the output of
//! `/github subscribe list features`, read as far as it can be (ADR-0097
//! decision 1). The features and filters are those GitHub documents at
//! <https://docs.github.com/en/integrations/how-tos/slack/customize-notifications>.

use std::collections::BTreeSet;

use herald_core::Signal;

use super::mapped::{Feed, Imported, Place, Runs, Target, Told, Verdict, Wants};

/// The command each pasted subscription starts with.
const COMMAND: &str = "/github";

/// The features a new subscription takes where it names none.
const DEFAULTS: [Feature; 5] = [
    Feature::Issues,
    Feature::Pulls,
    Feature::Commits,
    Feature::Releases,
    Feature::Deployments,
];

/// What the app's `workflows` takes where it is given no filter: runs of
/// pull requests into the default branch.
const WORKFLOW_DEFAULT: &str = "the app's default, runs of pull requests into the default branch, is written as every run a pull request started, on any branch";

/// A feature a subscription takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Feature {
    Issues,
    Pulls,
    Commits,
    Releases,
    Deployments,
    Reviews,
    Comments,
    Branches,
    Discussions,
    Workflows,
}

impl Feature {
    /// The feature `word` names, a branch or filter after `:` aside.
    fn named(word: &str) -> Option<Self> {
        let name = word.split_once(':').map_or(word, |(name, _)| name);
        Some(match name {
            "issues" => Self::Issues,
            "pulls" => Self::Pulls,
            "commits" => Self::Commits,
            "releases" => Self::Releases,
            "deployments" => Self::Deployments,
            "reviews" => Self::Reviews,
            "comments" => Self::Comments,
            "branches" => Self::Branches,
            "discussions" => Self::Discussions,
            "workflows" => Self::Workflows,
            _ => return None,
        })
    }

    /// Its name, as the app writes it.
    const fn name(self) -> &'static str {
        match self {
            Self::Issues => "issues",
            Self::Pulls => "pulls",
            Self::Commits => "commits",
            Self::Releases => "releases",
            Self::Deployments => "deployments",
            Self::Reviews => "reviews",
            Self::Comments => "comments",
            Self::Branches => "branches",
            Self::Discussions => "discussions",
            Self::Workflows => "workflows",
        }
    }

    /// The signal it maps to, or why it has none.
    const fn mapped(self) -> Result<Signal, &'static str> {
        match self {
            Self::Issues => Ok(Signal::Issue),
            Self::Pulls => Ok(Signal::PullRequest),
            Self::Releases => Ok(Signal::Release),
            Self::Workflows => Ok(Signal::Run),
            Self::Commits => Err("herald announces no commits"),
            Self::Deployments => Err("herald announces no deployments"),
            Self::Reviews => Err("herald announces no reviews"),
            Self::Comments => Err("herald announces no comments"),
            Self::Branches => Err("herald announces no branches"),
            Self::Discussions => Err("herald announces no discussions"),
        }
    }
}

/// The workflow filters a `workflows:{…}` names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Filters {
    names: Vec<String>,
    events: Vec<String>,
    branches: Vec<String>,
    actors: Vec<String>,
}

/// One repository's or owner's subscription in the channel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Subscription {
    target: String,
    features: BTreeSet<Feature>,
    label: Option<String>,
    filters: Option<Filters>,
}

impl Subscription {
    fn new(target: &str, features: BTreeSet<Feature>) -> Self {
        Self {
            target: target.to_owned(),
            features,
            label: None,
            filters: None,
        }
    }
}

/// The words of `line`, each quoted run and `{…}` kept whole.
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut braced) = (false, false);
    for one in line.chars() {
        match one {
            '"' => quoted = !quoted,
            '{' if !quoted => braced = true,
            '}' if !quoted => braced = false,
            _ => {}
        }
        if one.is_whitespace() && !quoted && !braced {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        } else {
            word.push(one);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The quoted values of `text`, each between `"`, as `a","b` lists them.
fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(ToOwned::to_owned)
        .collect()
}

/// The label a `+label:"…"` names.
fn label_of(word: &str) -> Option<String> {
    word.strip_prefix("+label:")
        .and_then(|rest| quoted(rest).into_iter().next())
}

/// The filters of `workflows:{name:"a","b" event:"push" …}`.
fn filters_of(word: &str) -> Result<Option<Filters>, String> {
    let Some(inner) = word
        .strip_prefix("workflows:{")
        .and_then(|rest| rest.strip_suffix('}'))
    else {
        return if word == Feature::Workflows.name() {
            Ok(None)
        } else {
            Err(format!("\"{word}\" is not workflows:{{…}}"))
        };
    };
    let mut filters = Filters::default();
    for part in words(inner) {
        let (key, values) = part
            .split_once(':')
            .ok_or_else(|| format!("\"{part}\" is not a workflow filter"))?;
        let values = quoted(values);
        match key {
            "name" => filters.names.extend(values),
            "event" => filters.events.extend(values),
            "branch" => filters.branches.extend(values),
            "actor" => filters.actors.extend(values),
            _ => return Err(format!("\"{key}\" is not a workflow filter")),
        }
    }
    Ok(Some(filters))
}

/// The repository or owner `word` names: `owner/repo`, `owner`, or either
/// as a URL on the forge.
fn target_of(word: &str) -> Option<String> {
    let path = word
        .split_once("://")
        .map_or(word, |(_, rest)| {
            rest.split_once('/').map_or("", |(_, path)| path)
        })
        .trim_end_matches('/');
    let segments = path.split('/').collect::<Vec<_>>();
    let named = |segment: &&str| {
        !segment.is_empty()
            && segment
                .chars()
                .all(|one| one.is_ascii_alphanumeric() || "-_.".contains(one))
    };
    (matches!(segments.len(), 1 | 2) && segments.iter().all(named)).then(|| path.to_owned())
}

/// The subscriptions pasted `lines` leave in the channel: each command
/// read strictly, refusing the whole paste at the first it cannot read.
fn commanded(lines: &[String]) -> Result<Vec<Subscription>, String> {
    let mut held: Vec<Subscription> = Vec::new();
    for line in lines {
        let words = words(line);
        let refused = |why: &str| format!("\"{line}\" is not read: {why}; nothing was written");
        let (subscribing, target, rest) = match words.as_slice() {
            [command, verb, target, rest @ ..] if command == COMMAND => match verb.as_str() {
                "subscribe" => (true, target, rest),
                "unsubscribe" => (false, target, rest),
                _ => return Err(refused("it is neither subscribe nor unsubscribe")),
            },
            _ => {
                return Err(refused(
                    "it is not /github subscribe or unsubscribe with a repository",
                ));
            }
        };
        let target = target_of(target).ok_or_else(|| refused("it names no owner/repo"))?;
        let mut features = BTreeSet::new();
        let mut label = None;
        let mut filters = None;
        for word in rest {
            if word.starts_with("+label:") {
                label = Some(label_of(word).ok_or_else(|| refused("its label is not quoted"))?);
            } else if let Some(feature) = Feature::named(word) {
                if feature == Feature::Workflows {
                    filters = filters_of(word).map_err(|why| refused(&why))?;
                }
                features.insert(feature);
            } else {
                return Err(refused(&format!("\"{word}\" is no feature of the app")));
            }
        }
        let index = held.iter().position(|one| one.target == target);
        let found = index.and_then(|index| held.get_mut(index));
        match (subscribing, found) {
            (true, None) => {
                let mut subscription = Subscription::new(&target, DEFAULTS.into_iter().collect());
                subscription.features.extend(features);
                subscription.label = label;
                subscription.filters = filters;
                held.push(subscription);
            }
            (true, Some(subscription)) => {
                subscription.features.extend(features);
                subscription.label = label.or(subscription.label.take());
                subscription.filters = filters.or(subscription.filters.take());
            }
            (false, Some(_)) if features.is_empty() && label.is_none() => {
                held.retain(|one| one.target != target);
            }
            (false, Some(subscription)) => {
                subscription.features.retain(|one| !features.contains(one));
                if label.is_some() {
                    subscription.label = None;
                }
            }
            (false, None) => {}
        }
    }
    Ok(held)
}

/// The subscriptions a listing's `lines` name, read as far as they can be:
/// a line naming a repository starts its subscription, the features and
/// label a line names join the latest one, and each line naming neither is
/// told as not read.
fn listed(lines: &[String], origin: &str, imported: &mut Imported) -> Vec<Subscription> {
    let mut held: Vec<Subscription> = Vec::new();
    for line in lines {
        let words = words(line);
        let target = words
            .iter()
            .map(|word| word.trim_matches(|one: char| ",;:()[]".contains(one)))
            .find(|word| word.contains('/'))
            .and_then(target_of);
        let features = words
            .iter()
            .filter_map(|word| {
                Feature::named(word.trim_matches(|one: char| ",;()[]".contains(one)))
            })
            .collect::<BTreeSet<_>>();
        let label = words
            .iter()
            .find_map(|word| word.split_once("label:").map(|(_, rest)| quoted(rest)))
            .and_then(|labels| labels.into_iter().next());
        match (target, held.last_mut()) {
            (Some(target), _) => {
                let mut subscription = Subscription::new(&target, features);
                subscription.label = label;
                held.push(subscription);
            }
            (None, Some(last)) if !features.is_empty() || label.is_some() => {
                last.features.extend(features);
                last.label = label.or(last.label.take());
            }
            (None, _) => imported.tell(Told::of(origin, &format!("\"{line}\""), Verdict::Unread)),
        }
    }
    held
}

/// What the channel's subscriptions in pasted `lines` write, posting to
/// `place`, on the GitHub at `api` where it is not GitHub's own.
///
/// # Errors
///
/// Where a pasted command cannot be read, or nothing names a repository.
pub(super) fn imported(
    lines: &[String],
    place: &Place,
    api: Option<&str>,
) -> Result<Imported, String> {
    let lines = lines
        .iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    let mut imported = Imported::default();
    let origin = "the channel";
    let commands = lines.iter().any(|line| line.starts_with(COMMAND));
    let subscriptions = if commands {
        commanded(&lines)?
    } else {
        listed(&lines, origin, &mut imported)
    };
    if subscriptions.is_empty() && imported.told.is_empty() {
        return Err("nothing pasted names a subscription; paste the /github subscribe commands, or the output of /github subscribe list features".to_owned());
    }
    for subscription in &subscriptions {
        imported
            .feeds
            .extend(feed(subscription, place, api, &mut imported.told));
    }
    Ok(imported)
}

/// The feed of `subscription`, posting to `place`, each feature told; none
/// where no feature maps.
fn feed(
    subscription: &Subscription,
    place: &Place,
    api: Option<&str>,
    told: &mut Vec<Told>,
) -> Option<Feed> {
    let origin = format!("/github subscribe {}", subscription.target);
    let mut wants = Wants::default();
    for feature in &subscription.features {
        let verdict = match feature.mapped() {
            Err(why) => Verdict::Unmapped(why.to_owned()),
            Ok(signal) => {
                wants.signals.insert(signal);
                if *feature == Feature::Workflows {
                    workflows(subscription.filters.as_ref(), &mut wants.runs)
                } else {
                    Verdict::Mapped
                }
            }
        };
        told.push(Told::of(&origin, feature.name(), verdict));
    }
    if let Some(label) = &subscription.label {
        let what = format!("+label:\"{label}\"");
        let narrowed =
            wants.signals.contains(&Signal::PullRequest) || wants.signals.contains(&Signal::Issue);
        let verdict = if narrowed {
            wants.labels.push(label.clone());
            Verdict::Mapped
        } else {
            Verdict::Unmapped(
                "it narrows comments and reviews alone here, which herald does not announce"
                    .to_owned(),
            )
        };
        told.push(Told::of(&origin, &what, verdict));
    }
    if wants.signals.is_empty() {
        return None;
    }
    let (repository, owner) = if subscription.target.contains('/') {
        (Some(subscription.target.clone()), None)
    } else {
        (None, Some(subscription.target.clone()))
    };
    Some(Feed {
        origin,
        target: Target {
            forge: "github",
            repository,
            owner,
            api: api.map(ToOwned::to_owned),
        },
        place: place.clone(),
        wants,
    })
}

/// The runs `filters` take, written into `runs`, and what of them maps.
fn workflows(filters: Option<&Filters>, runs: &mut Runs) -> Verdict {
    let Some(filters) = filters else {
        runs.triggers.push("pull_request".to_owned());
        return Verdict::Partly(WORKFLOW_DEFAULT.to_owned());
    };
    runs.workflows.clone_from(&filters.names);
    runs.triggers.clone_from(&filters.events);
    runs.branches.clone_from(&filters.branches);
    if filters.actors.is_empty() {
        Verdict::Mapped
    } else {
        Verdict::Partly(format!(
            "a run's actor has no equivalent, so runs by others than {} are announced too",
            filters.actors.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests;
