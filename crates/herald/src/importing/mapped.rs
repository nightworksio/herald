//! What an import found, each item told, and the tables it writes for it
//! (ADR-0097 decisions 1 and 2): one destination per webhook or bot, one
//! source per repository or owner and filters, and one route per kind and
//! place, or a shipped preset where one fits.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use herald_core::Signal;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value, value};

use crate::edited::table_of;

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

/// The tables `imported` writes into `document`, and each secret they name.
pub(crate) fn written(
    document: &mut DocumentMut,
    imported: &Imported,
    bots: Bots<'_>,
) -> Result<Vec<Needed>, String> {
    let mut naming = Naming::of(document);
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
            table_of(document, "destinations", true)?.insert(&name, Item::Table(table));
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
        table_of(document, "sources", true)?.insert(name, Item::Table(table));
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
    for ((destination, kind, private), routed) in &routes {
        let noted = format!("\n# imported from {}\n", routed.origins.join(", "));
        if *kind == kind_of(Signal::Release) && routed.place.bot.is_none() && !private {
            let name = naming.free(&format!("{destination}-releases"));
            let mut adopted = Table::new();
            adopted.decor_mut().set_prefix(noted);
            adopted.insert("use", value(RELEASES_PRESET));
            adopted.insert("destination", value(destination.as_str()));
            adopted.insert("sources", value(listed(&routed.sources)));
            table_of(document, "presets", true)?.insert(&name, Item::Table(adopted));
            continue;
        }
        let mut route = Table::new();
        route.decor_mut().set_prefix(noted);
        route.insert("id", value(naming.free(&format!("{destination}-{kind}"))));
        route.insert("sources", value(listed(&routed.sources)));
        route.insert("kinds", value(listed([*kind])));
        route.insert("destination", value(destination.as_str()));
        route.insert(
            "template",
            value(format!("{}{kind}", herald_config::SHIPPED_PREFIX)),
        );
        if let Some(place) = &routed.place.bot {
            route.insert(routed.place.chat.place_key(), value(place.as_str()));
        }
        if *private {
            route.insert("private", value(true));
        }
        routes_of(document)?.push(route);
    }
    Ok(needed)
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

/// The `[[routes]]` array of `document`, made where it is absent.
fn routes_of(document: &mut DocumentMut) -> Result<&mut toml_edit::ArrayOfTables, String> {
    document
        .entry("routes")
        .or_insert_with(|| Item::ArrayOfTables(toml_edit::ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or_else(|| "routes is not written as [[routes]]; edit it by hand".to_owned())
}

/// The names `document` already takes, and those this import took.
struct Naming {
    taken: BTreeSet<String>,
}

impl Naming {
    /// Every destination, source, preset and route id `document` names.
    fn of(document: &DocumentMut) -> Self {
        let mut taken = BTreeSet::new();
        for section in ["destinations", "sources", "presets"] {
            if let Some(table) = document.get(section).and_then(Item::as_table_like) {
                taken.extend(table.iter().map(|(name, _)| name.to_owned()));
            }
        }
        if let Some(routes) = document.get("routes").and_then(Item::as_array_of_tables) {
            taken.extend(
                routes
                    .iter()
                    .filter_map(|route| route.get("id").and_then(Item::as_str))
                    .map(ToOwned::to_owned),
            );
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
/// `HERALD_<NAME>_<WHAT>`.
pub(crate) fn secret_name(name: &str, what: &str) -> String {
    let upper: String = name
        .chars()
        .map(|one| {
            if one.is_ascii_alphanumeric() {
                one.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("HERALD_{upper}_{what}")
}

/// `{ secret = "<name>" }`.
fn secret(name: &str) -> Value {
    Value::InlineTable(InlineTable::from_iter([("secret", Value::from(name))]))
}

/// `names` as an array of strings.
fn listed<'n>(names: impl IntoIterator<Item = impl AsRef<str> + 'n>) -> Value {
    Value::Array(
        names
            .into_iter()
            .map(|name| Value::from(name.as_ref()))
            .collect::<Array>(),
    )
}

/// The `[destinations.<name>]` table of `place`, and the secrets it names.
fn destination(place: &Place, name: &str, bots: Bots<'_>) -> (Table, Vec<Needed>) {
    let mut table = Table::new();
    table.insert("kind", value(place.chat.kind()));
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
            table.insert("homeserver", value(homeserver.as_str()));
            table.insert("token", value(secret(&token)));
            secrets.push(needed(&token, false));
        }
        (Chat::Teams, true) => {
            let password = named("APP_PASSWORD");
            if let Some(bot) = bots.teams {
                table.insert("app_id", value(bot.app_id.as_str()));
                table.insert("tenant", value(bot.tenant.as_str()));
            }
            table.insert("app_password", value(secret(&password)));
            secrets.push(needed(&password, false));
        }
        (chat, true) => {
            let token = named("TOKEN");
            if *chat == Chat::SlackGov {
                table.insert("domain", value("slack-gov.com"));
            }
            table.insert("token", value(secret(&token)));
            secrets.push(needed(&token, false));
        }
        (chat, false) => {
            let webhook = named("WEBHOOK");
            if *chat == Chat::SlackGov {
                table.insert("domain", value("slack-gov.com"));
            }
            table.insert("webhook", value(secret(&webhook)));
            secrets.push(needed(&webhook, true));
        }
    }
    (table, secrets)
}

/// The `[sources.<name>]` table of `target` announcing `signals`, narrowed
/// by its labels, confidential issues and runs.
fn source(
    target: &Target,
    signals: &BTreeSet<Signal>,
    (labels, confidential, runs): (&[String], bool, &Runs),
) -> Table {
    let mut table = Table::new();
    table.insert("kind", value(target.forge));
    if let Some(repository) = &target.repository {
        table.insert("repository", value(repository.as_str()));
    }
    if let Some(owner) = &target.owner {
        table.insert("owner", value(owner.as_str()));
    }
    if let Some(api) = &target.api {
        table.insert("api", value(api.as_str()));
    }
    table.insert(
        "signals",
        value(listed(signals.iter().map(|signal| signal.name()))),
    );
    let pulls = signals.contains(&Signal::PullRequest);
    let issues = signals.contains(&Signal::Issue);
    if pulls && !labels.is_empty() {
        table.insert("pulls", value(inline([("labels", listed(labels))])));
    }
    if issues && (!labels.is_empty() || confidential) {
        let mut chosen = Vec::new();
        if !labels.is_empty() {
            chosen.push(("labels", listed(labels)));
        }
        if confidential {
            chosen.push(("confidential", Value::from(true)));
        }
        table.insert("issues", value(inline(chosen)));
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
            table.insert("runs", value(inline(chosen)));
        }
    }
    table
}

/// An inline table of `keys`, in order.
fn inline<'k>(keys: impl IntoIterator<Item = (&'k str, Value)>) -> InlineTable {
    InlineTable::from_iter(keys)
}

#[cfg(test)]
mod tests;
