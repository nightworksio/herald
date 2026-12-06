use std::collections::BTreeMap;

use jiff::SignedDuration;

use crate::event::Event;
use crate::group::Grouping;
use crate::key::RouteId;
use crate::kind::Kind;
use crate::matching::Match;
use crate::revision::{Edits, LateRelease};
use crate::versions::Versions;

macro_rules! name {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// The name as the config writes it.
            #[must_use]
            pub fn new(name: impl Into<String>) -> Self {
                Self(name.into())
            }

            /// The name as written.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

name!(
    /// The name a config gives a source.
    SourceName
);
name!(
    /// The name a config gives a destination.
    DestinationName
);
name!(
    /// The name a config gives a template.
    TemplateName
);
name!(
    /// A role a route mentions, by the destination's id for it.
    RoleId
);

/// A secret, by the name the platform keeps it under: `{ secret = "NAME" }`.
/// The config holds this and never the secret's value (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq, Hash, schemars::JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct SecretRef {
    /// The secret's name.
    #[schemars(example = SecretRef::EXAMPLE)]
    pub secret: String,
}

impl SecretRef {
    /// How the schema shows a secret's name.
    const EXAMPLE: &str = "NAME";
}

/// How a secret is written, for an error that never repeats what was written
/// in its place.
pub const SECRET_FORM: &str = "a secret is written as { secret = \"NAME\" }, naming where the platform keeps it, never as its value";

/// How serde names a field the config leaves out, which holds no value to
/// repeat.
const MISSING: &str = "missing field";

struct SecretVisitor;

impl<'de> serde::de::Visitor<'de> for SecretVisitor {
    type Value = SecretRef;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(SECRET_FORM)
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<SecretRef, A::Error> {
        let mut secret = None;
        while let Some(key) = map.next_key::<String>()? {
            if key != "secret" || secret.is_some() {
                return Err(serde::de::Error::custom(SECRET_FORM));
            }
            secret = Some(map.next_value::<String>()?);
        }
        secret
            .filter(|name| !name.trim().is_empty())
            .map(|secret| SecretRef { secret })
            .ok_or_else(|| serde::de::Error::custom(SECRET_FORM))
    }
}

impl<'de> serde::Deserialize<'de> for SecretRef {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(SecretVisitor).map_err(kept)
    }
}

/// `error` with anything it could repeat of the written value replaced by
/// how a secret is written.
fn kept<E: serde::de::Error>(error: E) -> E {
    if error.to_string().starts_with(MISSING) {
        error
    } else {
        E::custom(SECRET_FORM)
    }
}

/// Which pre-releases a route takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Prereleases {
    /// Releases and pre-releases alike.
    #[default]
    Include,
    /// Releases only.
    Exclude,
    /// Pre-releases only.
    Only,
}

/// Where a route narrowing by areas reads the paths a pull request's head
/// changes, which its event's areas are those of (ADR-0072).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AreaPaths {
    /// From the pull request as herald keeps it, where its head is the
    /// event's: no request more, and no areas where they are not kept.
    #[default]
    Kept,
    /// From the forge as the event is delivered: one request more for each
    /// pull request event the route may take.
    Delivery,
}

/// The events a route takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// The sources it takes events from.
    pub sources: Vec<SourceName>,
    /// The kinds it takes; none means every kind.
    pub kinds: Vec<Kind>,
    /// Which pre-releases it takes.
    pub prereleases: Prereleases,
    /// The versions it takes; every event, with a version or without, where
    /// absent.
    pub versions: Option<Versions>,
    /// What of an event it narrows its sources' events by.
    pub matching: Match,
    /// Where it reads the paths an event's areas are those of.
    pub area_paths: AreaPaths,
}

/// The part of a route's filter that passes over an event, by the key a
/// route gives it under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKey {
    /// Its sources do not name the event's.
    Sources,
    /// Its kinds do not name the event's.
    Kinds,
    /// It takes no pre-release, or pre-releases alone.
    Prereleases,
    /// Its versions do not match the event's.
    Versions,
    /// What it narrows its sources' events by does not take the event.
    Match,
}

impl FilterKey {
    /// Every part, in the order a filter reads them.
    pub const ALL: [Self; 5] = [
        Self::Sources,
        Self::Kinds,
        Self::Prereleases,
        Self::Versions,
        Self::Match,
    ];

    /// The key a route gives it under.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sources => "sources",
            Self::Kinds => "kinds",
            Self::Prereleases => "prereleases",
            Self::Versions => "versions",
            Self::Match => "match",
        }
    }
}

impl Filter {
    /// Whether the filter takes `event`, which came from `source`.
    #[must_use]
    pub fn takes(&self, source: &SourceName, event: &Event) -> bool {
        self.refusal(source, event).is_none()
    }

    /// The first part of the filter that passes over `event`, which came
    /// from `source`; none where it takes it.
    #[must_use]
    pub fn refusal(&self, source: &SourceName, event: &Event) -> Option<FilterKey> {
        if self.sources.contains(source) {
            self.event_refusal(event)
        } else {
            Some(FilterKey::Sources)
        }
    }

    /// Whether the filter takes `event` by everything but its source.
    #[must_use]
    pub fn takes_event(&self, event: &Event) -> bool {
        self.event_refusal(event).is_none()
    }

    /// The first part of the filter but its sources that passes over
    /// `event`; none where it takes it.
    #[must_use]
    pub fn event_refusal(&self, event: &Event) -> Option<FilterKey> {
        let prerelease = match self.prereleases {
            Prereleases::Include => true,
            Prereleases::Exclude => !event.prerelease(),
            Prereleases::Only => event.prerelease(),
        };
        let version = self.versions.as_ref().is_none_or(|versions| {
            event
                .version()
                .is_some_and(|version| versions.takes(version))
        });
        if !(self.kinds.is_empty() || self.kinds.contains(event.kind())) {
            Some(FilterKey::Kinds)
        } else if !prerelease {
            Some(FilterKey::Prereleases)
        } else if !version {
            Some(FilterKey::Versions)
        } else if !self.matching.takes(event) {
            Some(FilterKey::Match)
        } else {
            None
        }
    }
}

/// The routes an owner's member names, beside its source's or in their
/// place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reach {
    /// The routes it names.
    pub routes: Vec<RouteId>,
    /// Whether they are the only routes it reaches.
    pub only: bool,
}

impl Reach {
    /// Whether `route` takes `event` of the member, which came from
    /// `source`: by everything but the source where the member names the
    /// route, and as the route's filter says where its routes are not the
    /// only ones.
    #[must_use]
    pub fn takes(&self, route: &Route, source: &SourceName, event: &Event) -> bool {
        self.refusal(route, source, event).is_none()
    }

    /// The first part of `route`'s filter that passes over `event` of the
    /// member, which came from `source`, as [`Reach::takes`] reads it; none
    /// where it takes it.
    #[must_use]
    pub fn refusal(&self, route: &Route, source: &SourceName, event: &Event) -> Option<FilterKey> {
        if self.reaches(&route.id, route.filter.sources.contains(source)) {
            route.filter.event_refusal(event)
        } else {
            Some(FilterKey::Sources)
        }
    }

    /// Whether a member reaching this may reach `route`, which names
    /// `source` among its sources where `sourced`.
    #[must_use]
    pub fn reaches(&self, route: &RouteId, sourced: bool) -> bool {
        self.routes.contains(route) || (!self.only && sourced)
    }
}

/// The thread a route opens for each announcement, and when housekeeping
/// closes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    /// The template of the thread's name.
    pub name: String,
    /// How long after the announcement the thread is archived.
    pub archive_after: Option<SignedDuration>,
    /// How long after the announcement the thread is locked.
    pub lock_after: Option<SignedDuration>,
}

/// Who a route mentions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mentions {
    /// The roles it pings, where the destination has roles.
    pub roles: Vec<RoleId>,
    /// Whether it mentions the subscribers herald keeps, where the destination
    /// keeps none of its own.
    pub subscribers: bool,
    /// The text attribute whose value names the one person of `[people]`
    /// it mentions, where it mentions one: by their id on its destination,
    /// or, where it mails, as a recipient.
    pub people: Option<String>,
}

/// How a route keeps its newest announcement pinned: each pin unpins the
/// route's earlier one, found as this says (ADR-0011).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Pinning {
    /// Among the destination's pins, by the route marker herald's own posts
    /// carry. Every store serves it.
    #[default]
    Markers,
    /// By the pinned message the store remembers for the route. Only a store
    /// that keeps pins serves it.
    Store,
}

/// How a route delivers, in the features every destination describes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Delivery {
    /// Whether to crosspost the announcement.
    pub crosspost: bool,
    /// The thread to open for it.
    pub thread: Option<Thread>,
    /// Whether to pin it, unpinning the route's earlier pin, and how that
    /// pin is found.
    pub pin: Option<Pinning>,
    /// Who to mention.
    pub mentions: Mentions,
    /// What it does with a Release whose tag it already announced.
    pub late_release: LateRelease,
    /// Which changed announcements it edits the post of.
    pub edits: Edits,
    /// What it does with an announcement whose release the forge deleted.
    pub withdraw: crate::revision::Withdraw,
    /// How it gathers the events that share a key into one announcement,
    /// where it does.
    pub group: Option<Grouping>,
    /// Whether it keeps one post of each report it takes, edited each
    /// window where the destination edits (ADR-0056).
    pub living: bool,
    /// The buttons its posts carry that act on the forge, where it offers
    /// any (ADR-0098).
    pub act: Option<Acting>,
    /// Its quiet hours, where it keeps any (ADR-0096).
    pub quiet: Option<crate::quiet::Quiet>,
}

/// The buttons a route's posts carry that act on the forge, how long each
/// offer lasts (ADR-0098), how a press is confirmed where the platform has
/// no confirm dialog, and the lengths a snooze offers (ADR-0105).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acting {
    /// The buttons, each kind once, in the order [`crate::Act`] declares
    /// them.
    pub acts: Vec<crate::Act>,
    /// How long each offer lasts after its post.
    pub lasts: SignedDuration,
    /// How a press is confirmed where the platform has no confirm dialog.
    pub confirm: crate::Confirm,
    /// The lengths a snooze offers, a button each.
    pub snooze: Vec<SignedDuration>,
    /// Whether the line a press's step is told in names the presser's
    /// forge login on a route not said private (ADR-0108).
    pub says_login: bool,
    /// Where that line goes (ADR-0108).
    pub line: crate::ActLine,
}

impl Acting {
    /// Whether one of its buttons signs in at the forge.
    #[must_use]
    pub fn signs_in(&self) -> bool {
        self.acts
            .iter()
            .flat_map(|act| act.verbs())
            .any(|verb| verb.signs_in())
    }
}

/// An event filter leading to a destination, a template and how to deliver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The route's stable id.
    pub id: RouteId,
    /// The events it takes.
    pub filter: Filter,
    /// Where it announces them.
    pub destination: DestinationName,
    /// What it renders them with; nothing where it publishes each event
    /// as an envelope, to a feed.
    pub rendering: Option<Rendering>,
    /// How it delivers them.
    pub delivery: Delivery,
}

/// What a route renders each event it takes with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rendering {
    /// One template, for every event.
    Template(TemplateName),
    /// The template of each event's kind, for every kind the route takes.
    Kinds(BTreeMap<Kind, TemplateName>),
}

impl Rendering {
    /// The template an event of `kind` is rendered with, where there is one.
    #[must_use]
    pub fn of(&self, kind: &Kind) -> Option<&TemplateName> {
        match self {
            Self::Template(template) => Some(template),
            Self::Kinds(kinds) => kinds.get(kind),
        }
    }

    /// The one template it renders every event with, where it renders by
    /// one.
    #[must_use]
    pub const fn template(&self) -> Option<&TemplateName> {
        match self {
            Self::Template(template) => Some(template),
            Self::Kinds(_) => None,
        }
    }
}

impl Route {
    /// Whether it takes `event` from `source`: as an owner's member's event
    /// where `reach` names the routes the member reaches, and as its filter
    /// says otherwise.
    #[must_use]
    pub fn takes(&self, reach: Option<&Reach>, source: &SourceName, event: &Event) -> bool {
        reach.map_or_else(
            || self.filter.takes(source, event),
            |reach| reach.takes(self, source, event),
        )
    }
}

/// Every route of `routes` that takes `event` from `source`, in the order the
/// routes are given.
#[must_use]
pub fn route<'a>(source: &SourceName, event: &Event, routes: &'a [Route]) -> Vec<&'a Route> {
    routes
        .iter()
        .filter(|route| route.filter.takes(source, event))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::event::tests::{draft, event};
    use crate::event::{Draft, Event};

    pub(crate) fn route_for(id: &str, source: &str) -> Route {
        Route {
            id: RouteId::new(id),
            filter: Filter {
                sources: vec![SourceName::new(source)],
                kinds: vec![],
                prereleases: Prereleases::Include,
                versions: None,
                matching: Match::default(),
                area_paths: AreaPaths::Kept,
            },
            destination: DestinationName::new("discord"),
            rendering: Some(Rendering::Template(TemplateName::new("package-release"))),
            delivery: Delivery::default(),
        }
    }

    #[test]
    fn a_secret_expects_its_written_form() {
        use serde::de::Expected;
        assert_eq!((&SecretVisitor as &dyn Expected).to_string(), SECRET_FORM);
    }

    fn prerelease() -> Event {
        Event::normalise(Draft {
            attributes: crate::versioned("v0.1.0", true),
            ..draft()
        })
        .unwrap()
    }

    fn source() -> SourceName {
        SourceName::new("php-mutation-gate")
    }

    #[test]
    fn a_route_takes_events_from_its_sources_only() {
        let route = route_for("r", "php-mutation-gate");
        assert!(route.filter.takes(&source(), &event()));
        assert!(!route.filter.takes(&SourceName::new("herald"), &event()));
    }

    #[test]
    fn a_route_takes_an_owner_s_member_s_event_as_the_member_reaches_it() {
        let route = route_for("r", "php-mutation-gate");
        let herald = SourceName::new("herald");
        assert!(route.takes(None, &source(), &event()));
        assert!(!route.takes(None, &herald, &event()));
        let naming = Reach {
            routes: vec![RouteId::new("r")],
            only: true,
        };
        assert!(route.takes(Some(&naming), &herald, &event()));
        assert!(!route.takes(Some(&Reach::default()), &herald, &event()));
    }

    #[test]
    fn a_route_with_kinds_takes_those_kinds_only() {
        let mut route = route_for("r", "php-mutation-gate");
        route.filter.kinds = vec![Kind::PACKAGE_VERSION];
        assert!(!route.filter.takes(&source(), &event()));
        route.filter.kinds = vec![Kind::PACKAGE_VERSION, Kind::RELEASE];
        assert!(route.filter.takes(&source(), &event()));
    }

    #[test]
    fn a_route_takes_the_prereleases_it_asks_for() {
        let mut route = route_for("r", "php-mutation-gate");
        let cases = [
            (Prereleases::Include, true, true),
            (Prereleases::Exclude, true, false),
            (Prereleases::Only, false, true),
        ];
        for (prereleases, release, pre) in cases {
            route.filter.prereleases = prereleases;
            assert_eq!(
                route.filter.takes(&source(), &event()),
                release,
                "{prereleases:?}"
            );
            assert_eq!(
                route.filter.takes(&source(), &prerelease()),
                pre,
                "{prereleases:?}"
            );
        }
    }

    #[test]
    fn a_route_with_versions_takes_an_event_whose_version_matches_only() {
        let mut route = route_for("r", "php-mutation-gate");
        route.filter.versions = Some(Versions::glob("v*.*.*"));
        assert!(route.filter.takes(&source(), &event()));
        route.filter.versions = Some(Versions::glob("*-alpine"));
        assert!(!route.filter.takes(&source(), &event()));
        let unversioned = Event::normalise(Draft {
            kind: Kind::FEED_ENTRY,
            attributes: std::collections::BTreeMap::new(),
            ..draft()
        })
        .unwrap();
        route.filter.versions = Some(Versions::glob("*"));
        assert!(!route.filter.takes(&source(), &unversioned));
        route.filter.versions = None;
        assert!(route.filter.takes(&source(), &unversioned));
    }

    #[test]
    fn a_secret_is_read_by_its_name_and_never_from_its_value() {
        let named: SecretRef =
            serde_json::from_str(r#"{"secret":"HERALD_DISCORD_TOKEN"}"#).unwrap();
        assert_eq!(named.secret, "HERALD_DISCORD_TOKEN");
        for written in [
            r#""xoxb-not-a-name""#,
            r#""missing field xoxb-not-a-name""#,
            r#"{"secret":""}"#,
            r#"{"secret":"A","secret":"B"}"#,
            r#"{"value":"xoxb-not-a-name"}"#,
            r#"{"secret":7}"#,
            "{}",
            "[]",
        ] {
            let error = serde_json::from_str::<SecretRef>(written)
                .unwrap_err()
                .to_string();
            assert!(error.starts_with(SECRET_FORM), "{error}");
            assert!(!error.contains("xoxb"), "{error}");
        }
    }

    #[test]
    fn a_secret_the_config_leaves_out_is_named_as_missing() {
        let missing = <serde_json::Error as serde::de::Error>::missing_field("token");
        assert_eq!(kept(missing).to_string(), "missing field `token`");
        let written = <serde_json::Error as serde::de::Error>::custom("xoxb-not-a-name");
        assert_eq!(kept(written).to_string(), SECRET_FORM);
    }

    #[test]
    fn prereleases_are_included_by_default() {
        assert_eq!(Prereleases::default(), Prereleases::Include);
    }

    #[test]
    fn routing_keeps_every_taking_route_in_order() {
        let routes = [
            route_for("first", "php-mutation-gate"),
            route_for("elsewhere", "herald"),
            route_for("second", "php-mutation-gate"),
        ];
        let ids: Vec<&str> = route(&source(), &event(), &routes)
            .iter()
            .map(|route| route.id.as_str())
            .collect();
        assert_eq!(ids, ["first", "second"]);
    }

    #[test]
    fn a_rendering_by_kind_has_a_template_for_its_kinds_alone() {
        let release = TemplateName::new("herald:release");
        let by_kind = Rendering::Kinds(BTreeMap::from([(Kind::RELEASE, release.clone())]));
        assert_eq!(by_kind.of(&Kind::RELEASE), Some(&release));
        assert_eq!(by_kind.of(&Kind::RUN), None);
        assert_eq!(by_kind.template(), None);
        let one = Rendering::Template(release.clone());
        assert_eq!(one.of(&Kind::RUN), Some(&release));
        assert_eq!(one.template(), Some(&release));
    }

    #[test]
    fn names_keep_what_they_were_given() {
        assert_eq!(SourceName::new("s").as_str(), "s");
        assert_eq!(DestinationName::new("d").as_str(), "d");
        assert_eq!(TemplateName::new("t").as_str(), "t");
        assert_eq!(RoleId::new("1").as_str(), "1");
    }

    #[test]
    fn a_route_s_match_narrows_what_its_sources_give() {
        let mut route = route_for("r", "php-mutation-gate");
        route.filter.matching = Match {
            projects: vec![crate::Glob::new("other-*").unwrap()],
            ..Match::default()
        };
        assert!(!route.filter.takes(&source(), &event()));
        assert!(!route.filter.takes_event(&event()));
        route.filter.matching.projects = vec![crate::Glob::new("php-*").unwrap()];
        assert!(route.filter.takes(&source(), &event()));
        assert!(route.filter.takes_event(&event()));
    }

    #[test]
    fn a_member_reaches_the_routes_it_names_beside_or_in_place_of_its_source_s() {
        let sourced = route_for("sourced", "php-mutation-gate");
        let named = route_for("named", "elsewhere");
        let none = Reach::default();
        assert!(none.takes(&sourced, &source(), &event()));
        assert!(!none.takes(&named, &source(), &event()));
        let beside = Reach {
            routes: vec![RouteId::new("named")],
            only: false,
        };
        assert!(beside.takes(&sourced, &source(), &event()));
        assert!(beside.takes(&named, &source(), &event()));
        assert!(beside.reaches(&RouteId::new("named"), false));
        assert!(beside.reaches(&RouteId::new("sourced"), true));
        assert!(!beside.reaches(&RouteId::new("sourced"), false));
        let only = Reach {
            only: true,
            ..beside
        };
        assert!(!only.takes(&sourced, &source(), &event()));
        assert!(only.takes(&named, &source(), &event()));
        assert!(!only.reaches(&RouteId::new("sourced"), true));
        let mut pre_only = named;
        pre_only.filter.prereleases = Prereleases::Only;
        assert!(!only.takes(&pre_only, &source(), &event()));
    }

    #[test]
    fn a_filter_names_the_first_of_its_keys_that_passes_over_an_event() {
        let mut route = route_for("r", "php-mutation-gate");
        assert_eq!(route.filter.refusal(&source(), &event()), None);
        assert_eq!(
            route.filter.refusal(&SourceName::new("herald"), &event()),
            Some(FilterKey::Sources)
        );
        route.filter.matching.projects = vec![crate::Glob::new("other-*").unwrap()];
        assert_eq!(route.filter.event_refusal(&event()), Some(FilterKey::Match));
        route.filter.versions = Some(Versions::glob("v9.*"));
        assert_eq!(
            route.filter.event_refusal(&event()),
            Some(FilterKey::Versions)
        );
        route.filter.prereleases = Prereleases::Only;
        assert_eq!(
            route.filter.event_refusal(&event()),
            Some(FilterKey::Prereleases)
        );
        route.filter.kinds = vec![Kind::PACKAGE_VERSION];
        assert_eq!(
            route.filter.refusal(&source(), &event()),
            Some(FilterKey::Kinds)
        );
        assert_eq!(
            route.filter.refusal(&SourceName::new("herald"), &event()),
            Some(FilterKey::Sources)
        );
        assert_eq!(
            FilterKey::ALL.map(FilterKey::key),
            ["sources", "kinds", "prereleases", "versions", "match"]
        );
    }

    #[test]
    fn a_member_s_reach_names_the_key_that_passes_over_its_event() {
        let named = route_for("named", "elsewhere");
        let only = Reach {
            routes: vec![RouteId::new("named")],
            only: true,
        };
        assert_eq!(only.refusal(&named, &source(), &event()), None);
        assert_eq!(
            Reach::default().refusal(&named, &source(), &event()),
            Some(FilterKey::Sources)
        );
        let mut kinds = named;
        kinds.filter.kinds = vec![Kind::PACKAGE_VERSION];
        assert_eq!(
            only.refusal(&kinds, &source(), &event()),
            Some(FilterKey::Kinds)
        );
    }
}
