//! What an import found, each item told, and the tables it writes for it
//! (ADR-0097 decisions 1 and 2): one destination per webhook or bot, one
//! source per repository or owner and filters, and one route per kind and
//! place, or a shipped preset where one fits.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use herald_core::Signal;
use lunarlight_config::Toml;
use lunarlight_config::toml::Value;
use lunarlight_redact::reference::{MOST_BYTES, MOST_WORD_BYTES};

use crate::edited::{inline, listed, put, secret, table, tabled, text};

/// The preset a webhook's route of releases alone is written as.
const RELEASES_PRESET: &str = "herald:announce-releases";

/// What became of one item an import read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Written as herald announces it.
    Mapped,
    /// Written, leaving out what this says.
    Partly(String),
    /// Not written: herald announces nothing like it, as this says.
    Unmapped(String),
    /// Not understood, so not written.
    Unread,
}

/// One item an import read, where it was read, and what became of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Told {
    /// Where it was read, such as `hook 12 of o/r`.
    pub(crate) origin: String,
    /// What it is, such as `releases`.
    pub(crate) what: String,
    /// What became of it.
    pub(crate) verdict: Verdict,
}

impl Told {
    /// `what` of `origin`, told as `verdict`.
    pub(crate) fn of(origin: &str, what: &str, verdict: Verdict) -> Self {
        Self {
            origin: origin.to_owned(),
            what: what.to_owned(),
            verdict,
        }
    }
}

impl fmt::Display for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            origin,
            what,
            verdict,
        } = self;
        match verdict {
            Verdict::Mapped => write!(f, "{origin}: {what}: mapped"),
            Verdict::Partly(why) => write!(f, "{origin}: {what}: mapped partly: {why}"),
            Verdict::Unmapped(why) => write!(f, "{origin}: {what}: no equivalent: {why}"),
            Verdict::Unread => write!(f, "{origin}: {what}: not read"),
        }
    }
}

/// A chat herald posts to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Chat {
    /// Discord.
    Discord,
    /// Slack.
    Slack,
    /// Slack's government cloud, at `slack-gov.com`.
    SlackGov,
    /// Microsoft Teams.
    Teams,
    /// Matrix, on the homeserver at this base URL.
    Matrix(String),
}

impl Chat {
    /// Its destination's `kind`.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Discord => "discord",
            Self::Slack | Self::SlackGov => "slack",
            Self::Teams => "teams",
            Self::Matrix(_) => "matrix",
        }
    }

    /// The key a bot's route names its place by.
    const fn place_key(&self) -> &'static str {
        match self {
            Self::Discord | Self::Slack | Self::SlackGov => "channel",
            Self::Teams => "conversation",
            Self::Matrix(_) => "room",
        }
    }
}

/// Where a feed posts: a webhook of a chat, or a bot's place in it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    /// The chat.
    pub(crate) chat: Chat,
    /// The id of the place a bot posts to; none for a webhook.
    pub(crate) bot: Option<String>,
    /// The secret the old setup already names for the webhook's URL or the
    /// bot's token, kept by its name.
    pub(crate) secret: Option<String>,
    /// What tells one webhook from another, such as `hook 12`; the same for
    /// every place of one bot.
    pub(crate) key: String,
}

/// The repository or owner a feed's events are of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Target {
    /// The source's `kind`: `github`, `gitlab` or `forgejo`.
    pub(crate) forge: &'static str,
    /// The repository's path, for one repository.
    pub(crate) repository: Option<String>,
    /// The organization, group or user, for every repository of an owner.
    pub(crate) owner: Option<String>,
    /// The forge's API, where it is not the public instance's.
    pub(crate) api: Option<String>,
}

/// Which runs a feed takes.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Runs {
    /// Where runs are read from, as `runs.from` names them; Actions alone
    /// where empty.
    pub(crate) from: Vec<String>,
    /// The workflows, as globs; every one where empty.
    pub(crate) workflows: Vec<String>,
    /// What started them; every trigger where empty.
    pub(crate) triggers: Vec<String>,
    /// The branches, as globs; every branch where empty.
    pub(crate) branches: Vec<String>,
    /// How they ended; every conclusion where empty.
    pub(crate) conclusions: Vec<String>,
}

/// What a feed takes of its target's events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Wants {
    /// The signals.
    pub(crate) signals: BTreeSet<Signal>,
    /// The labels, any one of which a pull request or an issue carries.
    pub(crate) labels: Vec<String>,
    /// Whether confidential issues are taken, each to a private route.
    pub(crate) confidential: bool,
    /// Which runs.
    pub(crate) runs: Runs,
}

impl Wants {
    /// The filters, signals aside, that make a source of their own.
    fn filters(&self) -> (Vec<String>, bool, Runs) {
        (self.labels.clone(), self.confidential, self.runs.clone())
    }
}

/// What one old subscription, hook or step announced, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Feed {
    /// Where it was read.
    pub(crate) origin: String,
    /// The repository or owner.
    pub(crate) target: Target,
    /// Where it posted.
    pub(crate) place: Place,
    /// What it took.
    pub(crate) wants: Wants,
}

/// What an import read: each item told, and each feed it writes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Imported {
    /// Each item, as it is told.
    pub(crate) told: Vec<Told>,
    /// Each feed.
    pub(crate) feeds: Vec<Feed>,
}

impl Imported {
    /// `told` said, in order.
    pub(crate) fn tell(&mut self, told: Told) {
        self.told.push(told);
    }
}

/// A secret the written config names, and the place its value is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Needed {
    /// The secret's name.
    pub(crate) secret: String,
    /// The key of the place it is for.
    pub(crate) place: String,
    /// Whether it holds a webhook's URL; else a bot's credential.
    pub(crate) webhook: bool,
}

/// A Teams bot's app registration, which no old setup names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TeamsBot {
    /// Its Microsoft App ID.
    pub(crate) app_id: String,
    /// The id or domain of the Microsoft Entra tenant it is registered in.
    pub(crate) tenant: String,
}

/// What a bot needs that no old setup names.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Bots<'a> {
    /// A Teams bot's app registration.
    pub(crate) teams: Option<&'a TeamsBot>,
}

/// The tables `imported` writes into `file`, and each secret they name.
pub(crate) fn written(
    file: &mut Toml,
    imported: &Imported,
    bots: Bots<'_>,
) -> Result<Vec<Needed>, String> {
    for section in ["destinations", "sources", "presets"] {
        tabled(file, &[section])?;
    }
    if file.sectioned(&["routes"]) == Some(false) {
        return Err("routes is not written as [[routes]]; edit it by hand".to_owned());
    }
    let mut naming = Naming::of(file);
    let mut places: Vec<(Place, String)> = Vec::new();
    let mut needed = Vec::new();
    let mut destinations = Vec::new();
    for feed in &imported.feeds {
        let held = places
            .iter()
            .find(|(place, _)| same_destination(place, &feed.place))
            .map(|(_, name)| name.clone());
        let name = if let Some(name) = held {
            name
        } else {
            let name = naming.free(feed.place.chat.kind());
            let (table, secrets) = destination(&feed.place, &name, bots);
            put(file, &["destinations", &name], &table)?;
            needed.extend(secrets);
            places.push((feed.place.clone(), name.clone()));
            name
        };
        destinations.push(name);
    }
    let mut sources: Vec<(SourceKey, String, BTreeSet<Signal>)> = Vec::new();
    let mut source_names = Vec::new();
    for feed in &imported.feeds {
        let key = (feed.target.clone(), feed.wants.filters());
        let name = if let Some((_, name, signals)) =
            sources.iter_mut().find(|(held, _, _)| *held == key)
        {
            signals.extend(feed.wants.signals.iter().copied());
            name.clone()
        } else {
            let name = naming.free(&source_stem(&feed.target));
            sources.push((key, name.clone(), feed.wants.signals.clone()));
            name
        };
        source_names.push(name);
    }
    for ((target, (labels, confidential, runs)), name, signals) in &sources {
        let table = source(target, signals, (labels, *confidential, runs));
        put(file, &["sources", name], &table)?;
    }
    let mut routes: BTreeMap<RouteKey, Routed> = BTreeMap::new();
    for ((feed, destination), source) in imported.feeds.iter().zip(&destinations).zip(&source_names)
    {
        for signal in &feed.wants.signals {
            let private = *signal == Signal::Issue && feed.wants.confidential;
            let taking = routes
                .entry((destination.clone(), kind_of(*signal), private))
                .or_insert_with(|| Routed {
                    place: feed.place.clone(),
                    sources: BTreeSet::new(),
                    origins: Vec::new(),
                });
            taking.sources.insert(source.clone());
            if !taking.origins.contains(&feed.origin) {
                taking.origins.push(feed.origin.clone());
            }
        }
    }
    written_routes(file, &routes, &mut naming)?;
    Ok(needed)
}

/// Each of `routes` written into `file`, under a name `naming` frees: a
/// public release route to a destination with no bot as the adopted
/// releases preset, and every other one as a `[[routes]]` table, each
/// noting where it was imported from.
fn written_routes(
    file: &mut Toml,
    routes: &BTreeMap<RouteKey, Routed>,
    naming: &mut Naming,
) -> Result<(), String> {
    for ((destination, kind, private), routed) in routes {
        let noted = format!("imported from {}", routed.origins.join(", "));
        if *kind == kind_of(Signal::Release) && routed.place.bot.is_none() && !private {
            let name = naming.free(&format!("{destination}-releases"));
            let adopted = table([
                ("use", text(RELEASES_PRESET)),
                ("destination", text(destination)),
                ("sources", listed(&routed.sources)),
            ]);
            let path = ["presets", name.as_str()];
            put(file, &path, &adopted)?;
            commented(file, &path, &noted)?;
            continue;
        }
        let mut route = vec![
            ("id", text(&naming.free(&format!("{destination}-{kind}")))),
            ("sources", listed(&routed.sources)),
            ("kinds", listed([*kind])),
            ("destination", text(destination)),
            (
                "template",
                text(&format!("{}{kind}", herald_config::SHIPPED_PREFIX)),
            ),
        ];
        if let Some(place) = &routed.place.bot {
            route.push((routed.place.chat.place_key(), text(place)));
        }
        if *private {
            route.push(("private", Value::Bool(true)));
        }
        let at = match file.get(&["routes"]) {
            Some(Value::List(items)) => items.len(),
            _ => 0,
        };
        crate::worded(file.push(&["routes"], &table(route)))?;
        commented(file, &["routes", &at.to_string()], &noted)?;
    }
    Ok(())
}

/// `note` written above what `path` names in `file`.
fn commented(file: &mut Toml, path: &[&str], note: &str) -> Result<(), String> {
    crate::worded(file.comment(path, note))
}

/// A source's target and the filters that make it one of its own.
type SourceKey = (Target, (Vec<String>, bool, Runs));

/// A route's destination, kind, and whether it is private.
type RouteKey = (String, &'static str, bool);

/// What a route takes: its place, its sources and the feeds it came from.
struct Routed {
    place: Place,
    sources: BTreeSet<String>,
    origins: Vec<String>,
}

/// The kind of event `signal` announces, as `kinds` names it.
fn kind_of(signal: Signal) -> &'static str {
    match signal {
        Signal::Release | Signal::Tag => "release",
        Signal::Package => "package-version",
        Signal::Run => "run",
        Signal::Alert => "alert",
        Signal::PullRequest => "pull-request",
        Signal::Issue => "issue",
        Signal::Milestone => "milestone",
        Signal::Deployment => "deployment",
    }
}

/// Whether `one` and `other` post through the same destination: one
/// webhook, or one chat's bot.
fn same_destination(one: &Place, other: &Place) -> bool {
    one.chat == other.chat && one.key == other.key && one.bot.is_some() == other.bot.is_some()
}

/// The names `file` already takes, and those this import took.
struct Naming {
    taken: BTreeSet<String>,
}

impl Naming {
    /// Every destination, source, preset and route id `file` names.
    fn of(file: &Toml) -> Self {
        const NAMED: [&str; 3] = ["destinations", "sources", "presets"];
        let mut taken = BTreeSet::new();
        for (path, value) in file.settings() {
            match (path.as_slice(), value) {
                ([routes, _, id], Some(Value::Text(named))) if routes == "routes" && id == "id" => {
                    taken.insert(named);
                }
                ([section, name, ..], _) if NAMED.contains(&section.as_str()) => {
                    taken.insert(name.clone());
                }
                _ => {}
            }
        }
        Self { taken }
    }

    /// `stem`, or `stem-2`, `stem-3` and on, the first not taken, taken.
    fn free(&mut self, stem: &str) -> String {
        std::iter::once(stem.to_owned())
            .chain((2..=usize::MAX).map(|n| format!("{stem}-{n}")))
            .find(|name| self.taken.insert(name.clone()))
            .unwrap_or_default()
    }
}

/// The name a source of `target` starts from: its repository's or owner's
/// last segment, as a name herald takes.
fn source_stem(target: &Target) -> String {
    let path = target
        .repository
        .as_deref()
        .or(target.owner.as_deref())
        .unwrap_or_default();
    crate::init::written::named_after(path)
}

/// The secret a destination named `name` keeps its `what` in:
/// `HERALD_<NAME>_<WHAT>`, as a name the scrubber leaves. Each run of
/// letters and digits of `name` is a word, split where digits are followed
/// by a letter and after [`MOST_WORD_BYTES`] bytes; the words that
/// would make the name longer than [`MOST_BYTES`] are left out.
pub(crate) fn secret_name(name: &str, what: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for one in name.chars().map(|one| one.to_ascii_uppercase()) {
        let open = words.last_mut().filter(|word| {
            word.len() < MOST_WORD_BYTES
                && (one.is_ascii_digit() || !word.ends_with(|last: char| last.is_ascii_digit()))
        });
        match (one.is_ascii_alphanumeric(), open) {
            (false, _) => words.push(String::new()),
            (true, Some(word)) => word.push(one),
            (true, None) => words.push(one.to_string()),
        }
    }
    let room = MOST_BYTES.saturating_sub(format!("{HERALD}__{what}").len());
    let mut kept = String::new();
    for word in words.iter().filter(|word| !word.is_empty()) {
        let longer = if kept.is_empty() {
            word.len()
        } else {
            kept.len() + 1 + word.len()
        };
        if longer > room {
            break;
        }
        if !kept.is_empty() {
            kept.push('_');
        }
        kept.push_str(word);
    }
    if kept.is_empty() {
        format!("{HERALD}_{what}")
    } else {
        format!("{HERALD}_{kept}_{what}")
    }
}

/// The word every secret's name an import writes begins with.
const HERALD: &str = "HERALD";

/// The `[destinations.<name>]` table of `place`, and the secrets it names.
fn destination(place: &Place, name: &str, bots: Bots<'_>) -> (Value, Vec<Needed>) {
    let mut keys = vec![("kind", text(place.chat.kind()))];
    let named = |what: &str| {
        place
            .secret
            .clone()
            .unwrap_or_else(|| secret_name(name, what))
    };
    let needed = |secret: &str, webhook: bool| Needed {
        secret: secret.to_owned(),
        place: place.key.clone(),
        webhook,
    };
    let mut secrets = Vec::new();
    match (&place.chat, place.bot.is_some()) {
        (Chat::Matrix(homeserver), _) => {
            let token = named("TOKEN");
            keys.push(("homeserver", text(homeserver)));
            keys.push(("token", secret(&token)));
            secrets.push(needed(&token, false));
        }
        (Chat::Teams, true) => {
            let password = named("APP_PASSWORD");
            if let Some(bot) = bots.teams {
                keys.push(("app_id", text(&bot.app_id)));
                keys.push(("tenant", text(&bot.tenant)));
            }
            keys.push(("app_password", secret(&password)));
            secrets.push(needed(&password, false));
        }
        (chat, true) => {
            let token = named("TOKEN");
            if *chat == Chat::SlackGov {
                keys.push(("domain", text("slack-gov.com")));
            }
            keys.push(("token", secret(&token)));
            secrets.push(needed(&token, false));
        }
        (chat, false) => {
            let webhook = named("WEBHOOK");
            if *chat == Chat::SlackGov {
                keys.push(("domain", text("slack-gov.com")));
            }
            keys.push(("webhook", secret(&webhook)));
            secrets.push(needed(&webhook, true));
        }
    }
    (table(keys), secrets)
}

/// The `[sources.<name>]` table of `target` announcing `signals`, narrowed
/// by its labels, confidential issues and runs.
fn source(
    target: &Target,
    signals: &BTreeSet<Signal>,
    (labels, confidential, runs): (&[String], bool, &Runs),
) -> Value {
    let mut keys = vec![("kind", text(target.forge))];
    if let Some(repository) = &target.repository {
        keys.push(("repository", text(repository)));
    }
    if let Some(owner) = &target.owner {
        keys.push(("owner", text(owner)));
    }
    if let Some(api) = &target.api {
        keys.push(("api", text(api)));
    }
    keys.push((
        "signals",
        listed(signals.iter().map(|signal| signal.name())),
    ));
    let pulls = signals.contains(&Signal::PullRequest);
    let issues = signals.contains(&Signal::Issue);
    if pulls && !labels.is_empty() {
        keys.push(("pulls", inline([("labels", listed(labels))])));
    }
    if issues && (!labels.is_empty() || confidential) {
        let mut chosen = Vec::new();
        if !labels.is_empty() {
            chosen.push(("labels", listed(labels)));
        }
        if confidential {
            chosen.push(("confidential", Value::Bool(true)));
        }
        keys.push(("issues", inline(chosen)));
    }
    if signals.contains(&Signal::Run) {
        let mut chosen = Vec::new();
        if !runs.from.is_empty() {
            chosen.push(("from", listed(&runs.from)));
        }
        for (key, names) in [
            ("workflows", &runs.workflows),
            ("triggers", &runs.triggers),
            ("branches", &runs.branches),
            ("conclusions", &runs.conclusions),
        ] {
            if !names.is_empty() {
                chosen.push((key, listed(names)));
            }
        }
        if !chosen.is_empty() {
            keys.push(("runs", inline(chosen)));
        }
    }
    table(keys)
}

#[cfg(test)]
mod tests;
