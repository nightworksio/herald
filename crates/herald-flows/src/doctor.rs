//! What a config asks for that a layer cannot serve, and what it leaves to
//! chance (ADR-0002).

use std::collections::BTreeSet;

use herald_config::{Config, Guard, KeyCache, RouteConfig, Server, Unfilled, Variable};
use herald_core::{
    Edits, Features, Inbound, LateRelease, Pinning, Pins, RecordKind, Sandbox, Signal, Threads,
    Withdraw,
};
use herald_kinds::{Bound, Carried, Registering};

use crate::acting::{Claimed, Projects};

mod apps;
mod areas;
mod codeowners;
mod federation;
mod layer;
mod mailing;
mod merging;
mod off;
mod online;
mod peers;
mod pressing;
mod quiet;
mod recalls;
mod status;
mod tasks;
mod teams;
mod unreached;
mod views;
mod wrangler;

pub use codeowners::{MOST_SKIPPED_NAMED, codeowners};
pub use federation::{
    Federation, FeedShown, GrantShown, OwnKey, PeerShown, Pulls, PushShown, Reached, RunShown,
    Shown, SourceShown, federation,
};
pub use layer::{Cadence, Egress, Here, Layer, Memory, Period, Rounds, Smtp, Tier, Upgrade, Wake};
pub use merging::{Workflow, unsigned};
pub use online::{kept_tokens, keys, online, secrets};
pub use peers::{granted, handed_over, shared};
pub use recalls::recalls;
pub use teams::forge_teams;
pub use wrangler::Wrangler;
use wrangler::deployed;

/// A feature the config asks for that this herald cannot serve (ADR-0002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// What the config asks for.
    pub feature: String,
    /// The config key that asks for it.
    pub key: String,
    /// Why it cannot be served, and what would serve it.
    pub why: String,
    /// The first layer that serves it, where any does.
    pub first_layer: Option<Tier>,
}

/// What doctor finds in a config: the gaps, and what the config leaves to
/// chance without being a gap.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Findings {
    /// The features that cannot be served.
    pub gaps: Vec<Gap>,
    /// What holds, at a cost worth knowing.
    pub notes: Vec<String>,
    /// What no run could get past.
    pub mistakes: Vec<String>,
    /// Each value still to fill, as a placeholder holds its place, with
    /// what no run reads until it is filled (ADR-0006).
    pub unfilled: Vec<String>,
}

impl Findings {
    /// These findings, followed by `more`.
    pub fn extend(&mut self, more: Self) {
        self.gaps.extend(more.gaps);
        self.notes.extend(more.notes);
        self.mistakes.extend(more.mistakes);
        self.unfilled.extend(more.unfilled);
    }

    /// `gap`, where `here` holds the config to what is set here, and else
    /// a note that it is served only where its setting is made.
    fn unless_set(&mut self, here: &Here, gap: Gap) {
        if here.online {
            self.gaps.push(gap);
        } else {
            self.notes.push(format!(
                "{}: {} is served only where its setting is made: {}.",
                gap.key, gap.feature, gap.why
            ));
        }
    }
}

/// What the markers store cannot hold apart (ADR-0005).
const UNGUARDED: &str = "The markers store has no compare-and-set, so two runs at once can both post an announcement; run one herald at a time, or choose a store that keeps records.";

/// What the markers store cannot run (ADR-0005).
const UNPOLLED: &str = "`herald poll` stops on the markers store, which keeps no cursors; announcing each release from its own event needs none.";

/// Why a layer with no endpoint serves nothing posted to herald.
const UNHOSTED: &str = "it is served at herald's endpoint, which this layer has none of";

/// The variable that says a host's own egress refuses private addresses
/// (ADR-0017).
pub const EGRESS_GUARDED: &str = "HERALD_EGRESS_GUARDED";

/// Whether `value`, of [`EGRESS_GUARDED`], says the host's own egress
/// refuses private addresses.
#[must_use]
pub fn egress_guarded(value: Option<&str>) -> bool {
    value == Some("true")
}

/// Each soundness bound the config sets above its default, as a note: what
/// herald holds a request or a template to is looser than it ships with.
fn loosened(config: &Config, notes: &mut Vec<String>) {
    let inbound = &config.server.inbound;
    let render = &config.render;
    let bounds = [
        (
            "server.body",
            config.server.body > Server::BODY,
            "an inbound request's body may hold more",
        ),
        (
            "server.inbound.replay_window",
            inbound.replay_window > Inbound::DEFAULT.replay_window,
            "a copy of a signed request is let through for longer",
        ),
        (
            "server.inbound.signatures",
            inbound.signatures > Inbound::DEFAULT.signatures,
            "a request may make herald check more signatures",
        ),
        (
            "server.inbound.covered",
            inbound.covered > Inbound::DEFAULT.covered,
            "a signature may make herald read more headers",
        ),
        (
            "server.keys.document",
            inbound.document > Inbound::DEFAULT.document,
            "a key's or an actor's document herald reads may hold more",
        ),
        (
            "http.body",
            config.http.body > herald_ports::Outbound::BODY,
            "a response herald reads may hold more",
        ),
        (
            "render.fuel",
            render.fuel > Sandbox::DEFAULT.fuel,
            "a template may run longer",
        ),
        (
            "render.recursion",
            render.recursion > Sandbox::DEFAULT.recursion,
            "a template may nest deeper",
        ),
        (
            "render.output",
            render.output > Sandbox::DEFAULT.output,
            "a template may write more",
        ),
    ];
    let store = [(
        "store.attempts".to_owned(),
        config.attempts.loosened(),
        "a write that keeps losing races is tried more times",
    )]
    .into_iter()
    .chain(
        config
            .store
            .loosened()
            .into_iter()
            .map(|(key, cost)| (format!("store.{key}"), true, cost)),
    );
    let bounds = bounds
        .into_iter()
        .map(|(key, above, cost)| (key.to_owned(), above, cost))
        .chain(store);
    for (key, above, cost) in bounds {
        if above {
            notes.push(format!(
                "{key} is set above its default, so {cost}; set it back where nothing needs it."
            ));
        }
    }
}

fn gap(feature: &str, key: String, why: String) -> Gap {
    Gap {
        feature: feature.to_owned(),
        key,
        why,
        first_layer: None,
    }
}

/// `names`, listed in a sentence, the last joined by `last`.
fn listed(names: &[&str], last: &str) -> String {
    match names.split_last() {
        Some((final_name, rest)) if !rest.is_empty() => {
            format!("{} {last} {final_name}", rest.join(", "))
        }
        _ => names.join(""),
    }
}

/// What a marker key derived from each destination's credential costs
/// where herald reads markers back: on the markers store, and on each route
/// that finds its earlier pin by its marker (ADR-0011).
fn derived(config: &Config, notes: &mut Vec<String>) {
    if config.marker_key.is_some() {
        return;
    }
    let mut costs = Vec::new();
    if config.store.reads_posts() {
        costs.push(
            "the markers store can post again an announcement made before the rotation".to_owned(),
        );
    }
    let pinning: Vec<&str> = config
        .routes
        .iter()
        .filter(|route| route.route.delivery.pin == Some(Pinning::Markers))
        .map(|route| route.route.id.as_str())
        .collect();
    match pinning.as_slice() {
        [] => {}
        [route] => costs.push(format!(
            "the route {route} leaves its pin from before the rotation pinned, as pin = \"markers\" finds that pin by its marker"
        )),
        routes => costs.push(format!(
            "the routes {} leave their pins from before the rotation pinned, as pin = \"markers\" finds those pins by their markers",
            listed(routes, "and")
        )),
    }
    if !costs.is_empty() {
        notes.push(format!(
            "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so {}. Set [markers] key = {{ secret = \"HERALD_MARKER_SECRET\" }} to keep them.",
            costs.join(", and ")
        ));
    }
}

fn unpinned(config: &Config, index: usize, route: &RouteConfig, gaps: &mut Vec<Gap>) {
    if route.route.delivery.pin != Some(Pinning::Store) || config.store.keeps(RecordKind::Pins) {
        return;
    }
    let or = config
        .store
        .kept_by(RecordKind::Pins)
        .map_or_else(String::new, |hint| format!("{hint}, or "));
    gaps.push(gap(
        "a pin the store remembers",
        format!("routes[{index}].pin"),
        format!(
            "the {} store keeps no pins; {or}set pin = \"markers\"",
            config.store.kind()
        ),
    ));
}

/// Each project of a source or app that a route announcing each project
/// as an actor of its own names no actor for (ADR-0036).
fn unnamed(config: &Config, index: usize, route: &RouteConfig, gaps: &mut Vec<Gap>) {
    let Some(projects) = Projects::of(config, route) else {
        return;
    };
    for (_, project) in projects.named() {
        if let Some(Err(why)) = route.options.names(project) {
            gaps.push(unnamed_gap(route, index, project, &why));
        }
    }
}

/// That `route`, the config's route `index`, announces nothing of
/// `project`, as `why` says it names no actor.
fn unnamed_gap(route: &RouteConfig, index: usize, project: &str, why: &str) -> Gap {
    gap(
        &format!(
            "announcing {project} on the route {} as an actor of its own",
            route.route.id.as_str()
        ),
        format!("routes[{index}].actor"),
        format!("{why}; its events skip the route until the template names an actor for it"),
    )
}

fn unkept(config: &Config, index: usize, route: &RouteConfig, gaps: &mut Vec<Gap>) {
    let key = |field: &str| format!("routes[{index}].{field}");
    if !route.profile.features.reads_back {
        let cannot = config
            .destinations
            .get(&route.route.destination)
            .map_or(herald_kinds::UNREAD, |destination| destination.unread_why());
        gaps.push(gap(
            "sending each announcement once",
            key("destination"),
            format!("the markers store reads announcements back from their posts, and {cannot}; post through a bot to a text or announcement channel, or choose a store that keeps records"),
        ));
    }
}

/// Each note a destination of `config` gives of itself.
fn noted(config: &Config, notes: &mut Vec<String>) {
    for (name, destination) in &config.destinations {
        for note in destination.notes() {
            notes.push(format!("The destination {} {note}", name.as_str()));
        }
    }
}

/// A note for each route that withdraws a deleted release's posts to a
/// destination that deletes none (ADR-0048).
fn undeleted(config: &Config, notes: &mut Vec<String>) {
    for route in &config.routes {
        if route.route.delivery.withdraw == Withdraw::Delete && !route.profile.features.edits {
            notes.push(format!(
                "The route {} keeps a deleted release's posts, as its destination deletes none; set withdraw = \"keep\" to say so.",
                route.route.id.as_str()
            ));
        }
    }
}

/// Why a store kind outside `stores` cannot be served.
#[must_use]
pub fn unserved(stores: &[&str], at: &str) -> String {
    format!(
        "this herald keeps records in {}; set [{at}] kind to one of them",
        listed(stores, "or")
    )
}

/// The commands `config`'s destinations take that `layer` cannot carry to
/// herald, each named with the `layers` that can (ADR-0016).
fn unanswered(config: &Config, layer: &Layer, layers: &[Layer], gaps: &mut Vec<Gap>) {
    let holders: Vec<&str> = layers
        .iter()
        .filter(|layer| layer.sessions)
        .map(|layer| layer.name)
        .collect();
    let carrying = |session: Option<&str>| {
        let Some(session) = session.filter(|_| !holders.is_empty()) else {
            return String::new();
        };
        format!(
            ", or carry them over {session} on the {} layer",
            listed(&holders, "or")
        )
    };
    let holding = if holders.is_empty() {
        "no layer holds a session open; have".to_owned()
    } else {
        format!(
            "a session is held open only on the {} layer; run herald there, or have",
            listed(&holders, "or")
        )
    };
    for (name, destination) in &config.destinations {
        let Some(Carried {
            posted,
            what: carried,
            session,
        }) = destination.carried()
        else {
            continue;
        };
        let key = format!("destinations.{}.interactions.via", name.as_str());
        if posted && !layer.endpoint {
            gaps.push(gap(
                &format!("the {carried}"),
                key,
                format!(
                    "they are posted to herald's endpoint, which this layer has none of; run herald where it serves one{}",
                    carrying(session)
                ),
            ));
        } else if !posted && !layer.sessions {
            gaps.push(gap(
                "a session carrying commands",
                key,
                format!("{holding} the commands posted to herald's endpoint"),
            ));
        }
    }
}

/// What `config` asks of herald's endpoint, on a layer with none.
fn unhosted(config: &Config, gaps: &mut Vec<Gap>) {
    for (name, destination) in &config.destinations {
        if destination.acts() {
            gaps.push(gap(
                "herald's own ActivityPub actor",
                format!("destinations.{}", name.as_str()),
                UNHOSTED.to_owned(),
            ));
        }
    }
    for (name, source) in &config.sources {
        if source.webhook().is_some() {
            gaps.push(gap(
                "verified webhooks",
                format!("sources.{}.webhook", name.as_str()),
                format!("{UNHOSTED}; announce the run's own event, or poll the source"),
            ));
        }
        if source.pushed() {
            gaps.push(gap(
                "discovery by push",
                format!("sources.{}.discovery", name.as_str()),
                format!("{UNHOSTED}, so the owner is listed only where the source holds no listing or its selection changed; choose discovery \"list\""),
            ));
        }
    }
    for (name, app) in &config.github_apps {
        if app.webhook.is_some() {
            gaps.push(gap(
                "a GitHub App's webhooks",
                format!("github_apps.{name}.webhook"),
                format!("{UNHOSTED}; poll the sources reading as the App"),
            ));
        }
    }
    let logged = config.federation.pages.is_some();
    if config.federation.domain.is_some() && !logged {
        gaps.push(gap(
            "the instance's discovery document",
            "federation.domain".to_owned(),
            format!("{UNHOSTED}, so no peer reads the instance's keys"),
        ));
    }
    for (name, _) in config
        .destinations
        .iter()
        .filter(|(_, destination)| !logged && destination.feeding().is_some())
    {
        gaps.push(gap(
            "a herald feed",
            format!("destinations.{}", name.as_str()),
            format!("{UNHOSTED}, so no peer reads its envelopes"),
        ));
    }
    for (name, app) in &config.apps {
        if !app.tokens.is_empty() {
            gaps.push(gap(
                "the HTTP API",
                format!("apps.{name}.tokens"),
                format!("{UNHOSTED}; announce the app's events with herald announce --event"),
            ));
        }
    }
}

/// What `config` asks of herald's endpoint that `layer`, which serves one,
/// leaves to its host or its store.
fn hosted(config: &Config, layer: &Layer, here: &Here, findings: &mut Findings) {
    if !config.store.keeps_deliveries() {
        for (name, source) in &config.sources {
            if source.webhook().is_some() {
                findings.gaps.push(gap(
                    "refusing a replayed webhook",
                    format!("sources.{}.webhook", name.as_str()),
                    format!("the {} store keeps no deliveries, so a replay reaches the parser and only the ledger skips it; choose a store that keeps records", config.store.kind()),
                ));
            }
        }
    }
    for (name, source) in &config.sources {
        for note in source.notes() {
            findings
                .notes
                .push(format!("The source {}: {note}", name.as_str()));
        }
        if source.registering() != Registering::Never && config.server.url.is_none() {
            findings.notes.push(format!(
                "The source {name}: member_hooks points each project's webhook at [server] url, which the config gives none of; give it, or run herald hooks {name} --url <herald's address>",
                name = name.as_str()
            ));
        }
    }
    let actors: Vec<&str> = config
        .destinations
        .iter()
        .filter(|(_, destination)| destination.acts())
        .map(|(name, _)| name.as_str())
        .collect();
    if layer.egress == Egress::Unchecked && !here.guarded {
        for actor in &actors {
            findings.unless_set(
                here,
                gap(
                    "herald's own ActivityPub actor",
                    format!("destinations.{actor}"),
                    format!("the {} layer resolves names out of herald's sight, so the actor reads no key and delivers to no inbox until {EGRESS_GUARDED} is true; set it once the host's egress refuses private, loopback and link-local addresses", layer.name),
                ),
            );
        }
    }
    if !actors.is_empty()
        && layer.keyring == Memory::PerRequest
        && config.server.keys == KeyCache::Memory
    {
        findings.notes.push(format!(
            "[server.keys] cache is \"memory\", which the {} layer drops after each request, so every inbound activity has its signer's key read again; set cache = \"store\" to keep keys across requests.",
            layer.name
        ));
    }
}

/// Who asks `layer` for rounds, and where `config`'s `[schedule]` says
/// otherwise.
fn scheduled(config: &Config, layer: &Layer, here: &Here, findings: &mut Findings) {
    let schedule = config.schedule;
    let set = schedule.poll.is_some() || schedule.housekeep.is_some();
    let name = layer.name;
    match &layer.rounds {
        Rounds::Scheduled => {}
        Rounds::Workflow => {
            if set {
                findings.notes.push(format!("[schedule] sets nothing on the {name} layer: a scheduled workflow runs herald poll and herald housekeep as often as its cron says."));
            }
        }
        Rounds::Platform(cadence) => {
            let by = &cadence.by;
            let shipped = here.wrangler.is_none();
            let source = if shipped { " as shipped" } else { "" };
            findings.notes.push(format!(
                "On the {name} layer, {by} asks for rounds: a poll {} and housekeeping {}{}.",
                cadence.poll,
                cadence.housekeep,
                if shipped { ", as shipped" } else { "" }
            ));
            for (key, asked, period, what) in [
                ("schedule.poll", schedule.poll, &cadence.poll, "a poll"),
                (
                    "schedule.housekeep",
                    schedule.housekeep,
                    &cadence.housekeep,
                    "housekeeping",
                ),
            ] {
                if let Some(asked) = asked.filter(|asked| *period != crate::Period::Every(*asked)) {
                    findings.notes.push(format!("{key} is {asked:#}, while on the {name} layer {by} asks for {what} {period}{source}; set the two alike."));
                }
            }
        }
        Rounds::Asked => {
            let often = if set {
                " as often as [schedule] says, which asks for nothing there itself"
            } else {
                ""
            };
            findings.notes.push(format!("On the {name} layer, a round runs only when a request holding the round secret asks for it at POST /herald/round/poll, /herald/round/report or /herald/round/housekeep; have a scheduler send them{often}."));
        }
    }
    let secrets = layer.round_secrets;
    if let Some(first) = secrets.first()
        && !secrets
            .iter()
            .any(|secret| here.round_secrets.contains(*secret))
    {
        findings.unless_set(
            here,
            gap(
                "rounds of polling and housekeeping",
                (*first).to_owned(),
                format!(
                    "on the {name} layer a round runs only when a request holding {} asks for it, and none is set",
                    listed(secrets, "or")
                ),
            ),
        );
    }
}

/// What each route could do through its destination reached as a bot,
/// where it is reached otherwise.
fn webhooked(config: &Config, notes: &mut Vec<String>) {
    for route in &config.routes {
        let profiles = config
            .destinations
            .get(&route.route.destination)
            .and_then(|destination| destination.profile(&route.options));
        let Some((reached, Some(bot))) = profiles else {
            continue;
        };
        let lacking = lacked(reached.features, bot.features);
        if !lacking.is_empty() {
            notes.push(format!(
                "The route {} cannot {} through \"{}\" as it is reached; a bot token could.",
                route.route.id.as_str(),
                listed(&lacking, "or"),
                route.route.destination.as_str()
            ));
        }
    }
}

/// What each route does with an announcement that changed where it cannot
/// edit the post: a Release whose tag it announced is posted anew, and an
/// edited Release left as first announced; on a store that keeps only
/// markers, which records nothing of what a post shows, neither is
/// announced again (ADR-0034).
fn revising(config: &Config, notes: &mut Vec<String>) {
    let markers = config.store.reads_posts();
    for route in &config.routes {
        let signals: BTreeSet<Signal> = route
            .route
            .filter
            .sources
            .iter()
            .filter_map(|source| config.sources.get(source))
            .flat_map(|source| source.signals())
            .collect();
        let delivery = &route.route.delivery;
        let late = signals.contains(&Signal::Tag)
            && signals.contains(&Signal::Release)
            && delivery.late_release != LateRelease::Skip;
        let edited = signals.contains(&Signal::Release) && delivery.edits == Edits::Release;
        let id = route.route.id.as_str();
        if markers {
            if late || edited {
                notes.push(format!("The route {id} edits no post and posts no Release whose tag it announced anew, as the markers store keeps no record of what a post shows; choose a store that keeps records."));
            }
            continue;
        }
        let edits = config
            .destinations
            .get(&route.route.destination)
            .and_then(|destination| destination.profile(&route.options))
            .is_none_or(|(reached, _)| reached.features.edits);
        if !edits && late && delivery.late_release == LateRelease::Edit {
            notes.push(format!("The route {id} posts a Release whose tag it announced anew, as its destination cannot edit a post as it is reached; set late_release = \"skip\" to leave the tag's post."));
        }
        if !edits && edited {
            notes.push(format!("The route {id} leaves an edited Release as first announced, as its destination cannot edit a post as it is reached."));
        }
    }
}

/// What `reached` cannot do that `bot` can (ADR-0004).
fn lacked(reached: Features, bot: Features) -> Vec<&'static str> {
    [
        (bot.crosspost && !reached.crosspost, "crosspost"),
        (
            bot.threads == Threads::FromMessage && reached.threads != Threads::FromMessage,
            "open a thread from a message",
        ),
        (bot.pins != Pins::None && reached.pins == Pins::None, "pin"),
        (bot.edits && !reached.edits, "edit a post"),
        (
            bot.reads_back && !reached.reads_back,
            "read back its posts for markers",
        ),
        (bot.interactions && !reached.interactions, "take commands"),
    ]
    .into_iter()
    .filter_map(|(lacks, what)| lacks.then_some(what))
    .collect()
}

/// What `config`'s store asks that no run on `layer` serves, and what
/// serves the rest.
fn stored(config: &Config, layer: &Layer, findings: &mut Findings) {
    let at = config.store_key();
    let kind = config.store.kind();
    if !layer.stores.contains(&kind) {
        findings.gaps.push(gap(
            &format!("keeping records in {kind}"),
            format!("{at}.kind"),
            unserved(&layer.stores, &at),
        ));
    }
    if let Some((key, why)) = config.store.withheld() {
        findings.gaps.push(gap(
            &format!("keeping records in {kind}"),
            format!("{at}.{key}"),
            why.to_owned(),
        ));
    }
    if let Some(note) = config.store.note() {
        findings.notes.push(note.to_owned());
    }
}

/// What each other host's own store, of `config`'s, asks that no run on
/// that host, among `layers`, serves.
fn layered(config: &Config, layers: &[Layer], findings: &mut Findings) {
    for (host, layered) in &config.layers.each {
        if let Some(layer) = layers.iter().find(|layer| layer.name == host.as_str()) {
            stored(layered, layer, findings);
        }
    }
}

/// What the markers store, reading the routes' own posts, cannot serve.
fn marked(config: &Config, findings: &mut Findings) {
    status::keyless(config, &mut findings.gaps);
    for (index, route) in config.routes.iter().enumerate() {
        unkept(config, index, route, &mut findings.gaps);
    }
    if config.schedule.poll.is_some() {
        findings.gaps.push(gap(
            "polling every source",
            "schedule.poll".to_owned(),
            "the markers store keeps no cursors; choose a store that does".to_owned(),
        ));
    } else if !config.sources.is_empty() {
        findings.notes.push(UNPOLLED.to_owned());
    }
    for (index, _) in config
        .routes
        .iter()
        .enumerate()
        .filter(|(_, route)| route.route.delivery.group.is_some())
    {
        findings.gaps.push(gap(
            "grouping a route's announcements",
            format!("routes[{index}].group"),
            "the markers store keeps no held events; remove group, or choose a store that does"
                .to_owned(),
        ));
    }
    for (index, _) in config
        .routes
        .iter()
        .enumerate()
        .filter(|(_, route)| route.route.delivery.withdraw == Withdraw::Delete)
    {
        findings.gaps.push(gap(
            "withdrawing a deleted release's posts",
            format!("routes[{index}].withdraw"),
            "the markers store keeps no record to finish a withdrawal by; set withdraw = \"keep\", or choose a store that does"
                .to_owned(),
        ));
    }
    for (source, _) in config.sources.iter().filter(|(_, options)| options.holds()) {
        findings.gaps.push(gap(
            "holding a tag for its Release",
            format!("sources.{}.prefer", source.as_str()),
            "the markers store keeps no held events; set prefer = \"first\", or choose a store that does".to_owned(),
        ));
    }
    peers::unkept(config, &mut findings.gaps);
    if !config.federation.keys.is_empty() {
        findings.gaps.push(gap(
            "raising the key set's sequence with each new set",
            "federation.keys".to_owned(),
            "the markers store keeps no published key set, so peers read sequence 0 and take no new set; choose a store that does".to_owned(),
        ));
    }
    findings.notes.push(UNGUARDED.to_owned());
}

/// The routes that take a private or internal repository's events to a
/// place not declared private, by their sources or a member's override,
/// where `[doctor] private_to_public` warns of
/// them; where it refuses, the config does not load (ADR-0029).
fn exposed(config: &Config, notes: &mut Vec<String>) {
    if config.doctor.private_to_public != Guard::Warn {
        return;
    }
    for route in config.routes.iter().filter(|route| !route.private) {
        for (name, source) in &config.sources {
            let taken =
                route.route.filter.sources.contains(name) || source.names_route(&route.route.id);
            if taken && source.unlisted() {
                notes.push(format!(
                    "The route {} takes {}'s private or internal repositories to a place not declared private, as [doctor] private_to_public = \"warn\" lets it.",
                    route.route.id.as_str(),
                    name.as_str()
                ));
            }
        }
    }
}

/// The routes that take a private kind's events without saying whether
/// their place is private, where `[doctor] private_kinds` warns of them;
/// where it refuses, the config does not load.
fn unstated(config: &Config, notes: &mut Vec<String>) {
    if config.doctor.private_kinds != Guard::Warn {
        return;
    }
    for route in config
        .routes
        .iter()
        .filter(|route| !route.unstated.is_empty())
    {
        let kinds: Vec<&str> = route
            .unstated
            .iter()
            .map(herald_core::Kind::as_str)
            .collect();
        notes.push(format!(
            "The route {} takes {} events, which belong in private places, and says nothing of whether its place is private, as [doctor] private_kinds = \"warn\" lets it.",
            route.route.id.as_str(),
            kinds.join(", ")
        ));
    }
}

/// The sources whose bound on what their cursor remembers the store chose,
/// as the most its records hold (ADR-0042).
fn fitted(config: &Config, notes: &mut Vec<String>) {
    for (name, source) in &config.sources {
        if let Some(remembers) = source
            .remembers(config.peers.len())
            .filter(|remembers| remembers.bound == Bound::Fitted)
        {
            let lowered = Some(remembers.besides.join(" and "))
                .filter(|besides| !besides.is_empty())
                .map(|besides| format!(", with {besides} lowered to fit"))
                .unwrap_or_default();
            notes.push(format!(
                "The source {}'s {} is {}{lowered}, the most the {} store keeps in a record, as its options set none; set it to choose, or give a store that keeps more.",
                name.as_str(),
                remembers.key,
                remembers
                    .identities
                    .checked_div(remembers.per)
                    .unwrap_or(remembers.identities),
                config.store.kind()
            ));
        }
    }
}

/// The room a member with long notes takes in a group's record.
const MEMBER_ROOM: usize = 8 * 1024;

/// The routes that group more members than the store's records hold room
/// for with long notes (ADR-0045).
fn crowded(config: &Config, notes: &mut Vec<String>) {
    let Some(record) = config.store.most_record() else {
        return;
    };
    let room = record / MEMBER_ROOM;
    for route in &config.routes {
        if let Some(group) = route
            .route
            .delivery
            .group
            .as_ref()
            .filter(|group| group.most > room)
        {
            notes.push(format!(
                "The route {} groups up to {} members, and the {} store keeps at most {record} bytes in a record, room for about {room} members with long notes; each member past what a record holds is announced alone.",
                route.route.id.as_str(),
                group.most,
                config.store.kind()
            ));
        }
    }
}

/// The room an activity entry of an event one route took takes in a
/// sealed day record (ADR-0099).
const ENTRY_ROOM: usize = 390;

/// The activity record's day bound, where a record of the store holds
/// fewer entries than it keeps: each past what the record holds is
/// counted, not kept.
fn active(config: &Config, notes: &mut Vec<String>) {
    let (Some(record), Some(bounds)) = (config.store.most_record(), config.retention.activity)
    else {
        return;
    };
    let room = record / ENTRY_ROOM;
    if bounds.most > room {
        notes.push(format!(
            "[store] activity keeps up to {} entries a day, and the {} store keeps at most {record} bytes in a record, room for about {room} entries; each entry past what a day's record holds is counted, not kept.",
            bounds.most,
            config.store.kind()
        ));
    }
}

/// The routes that take a tag that moves with no versions pattern.
fn moving(config: &Config, notes: &mut Vec<String>) {
    for route in &config.routes {
        let moving = route.route.filter.sources.iter().find(|name| {
            config
                .sources
                .get(*name)
                .is_some_and(|source| source.moving_tags())
        });
        if let (Some(source), None) = (moving, &route.route.filter.versions) {
            notes.push(format!(
                "The route {} takes {}'s tags with no versions pattern, so a tag that moves, such as latest, is announced the first time it is pushed. Set versions = \"*.*.*\" on the route to leave such tags out.",
                route.route.id.as_str(),
                source.as_str()
            ));
        }
    }
}

/// What `config` asks for that `layer` cannot serve, and what it leaves to
/// chance, with `here`'s settings.
fn served(config: &Config, layer: &Layer, layers: &[Layer], here: &Here) -> Findings {
    let mut findings = Findings::default();
    unanswered(config, layer, layers, &mut findings.gaps);
    merging::stepped_on(config, (layer, layers), &mut findings);
    pressing::unpressed(config, layer, &mut findings.gaps);
    pressing::writing(config, layer, &mut findings.notes);
    pressing::approving(config, &mut findings);
    pressing::telling(config, &mut findings.notes);
    if layer.endpoint {
        hosted(config, layer, here, &mut findings);
    } else {
        unhosted(config, &mut findings.gaps);
    }
    derived(config, &mut findings.notes);
    loosened(config, &mut findings.notes);
    stored(config, layer, &mut findings);
    mailing::mailed(config, layer, &mut findings);
    tasks::ran(config, layer, &mut findings.gaps);
    status::proxied(config, layer, &mut findings.gaps);
    moving(config, &mut findings.notes);
    fitted(config, &mut findings.notes);
    crowded(config, &mut findings.notes);
    active(config, &mut findings.notes);
    exposed(config, &mut findings.notes);
    unstated(config, &mut findings.notes);
    webhooked(config, &mut findings.notes);
    revising(config, &mut findings.notes);
    undeleted(config, &mut findings.notes);
    noted(config, &mut findings.notes);
    views::reported(config, &mut findings.notes);
    views::kept(config, &mut findings);
    views::stated(config, &mut findings.notes);
    apps::unrouted(config, &mut findings.notes);
    areas::routed(config, &mut findings.notes);
    areas::codeowned(config, &mut findings.notes);
    tasks::decided(config, here, &mut findings.notes);
    peers::signed(config, &mut findings.notes);
    peers::bound(config, &mut findings);
    merging::queued(config, &mut findings);
    scheduled(config, layer, here, &mut findings);
    off::kept_off(config, &mut findings.notes);
    quiet::released(config, layer, &mut findings.notes);
    quiet::reported(config, &mut findings.notes);
    for (index, route) in config.routes.iter().enumerate() {
        unpinned(config, index, route, &mut findings.gaps);
        unnamed(config, index, route, &mut findings.gaps);
    }
    if config.store.reads_posts() {
        marked(config, &mut findings);
    }
    findings
        .mistakes
        .extend(Claimed::of_config(config).collisions(false));
    findings.unfilled = config.unfilled.iter().map(Unfilled::line).collect();
    findings.notes.extend(
        config
            .variables
            .iter()
            .filter(|read| read.set)
            .map(Variable::line),
    );
    findings
}

/// What `config`, as `layer`'s host reads it, asks for that `layer` cannot
/// serve, each gap with the first of `layers`, in ADR-0002's order, that
/// serves it, what each other host's own store asks that its host cannot
/// serve, and what it leaves to chance, with `here`'s settings (ADR-0002).
#[must_use]
pub fn doctor(config: &Config, layer: &Layer, layers: &[Layer], here: &Here) -> Findings {
    let config = &config.clone().on(layer.name);
    let layer = &deployed(layer, here.wrangler.as_ref());
    let mut findings = served(config, layer, layers, here);
    findings.notes.extend(
        here.wrangler
            .iter()
            .flat_map(|wrangler| wrangler.unbound(config)),
    );
    findings
        .notes
        .extend(unreached::unreached(config, layer, layers));
    for found in &mut findings.gaps {
        found.first_layer = layers
            .iter()
            .find(|candidate| {
                !served(config, candidate, layers, here)
                    .gaps
                    .iter()
                    .any(|other| other.key == found.key)
            })
            .map(|candidate| candidate.tier);
    }
    layered(config, layers, &mut findings);
    findings
}

#[cfg(test)]
mod tests;
