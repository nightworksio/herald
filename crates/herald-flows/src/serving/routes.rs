//! Every route herald serves, each its method and the template of its path
//! under `[server] base` (ADR-0155).

use herald_config::{Config, Root, StatusAccess};
use herald_pages::{
    CRAB, DEVICE, DONE, JSON, MARK, PAGE, REDIRECT, RELEASES, SIGNED_IN, STYLESHEET,
};
use herald_peers::discovery::NODEINFO;
use herald_peers::keys::WELL_KNOWN;
use herald_records::STORE;
use lunarlight_activitypub::nodeinfo::WELL_KNOWN as NODEINFO_LINKS;
use lunarlight_activitypub::webfinger::WELL_KNOWN as WEBFINGER;
use lunarlight_http::Method;

/// Where the server answers whether it is up.
pub const HEALTH: &str = "/healthz";

/// Where a forge delivers its webhooks, before the source's name.
pub(crate) const HOOKS: &str = "/hooks/";

/// A route herald serves, whatever host it is served on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// Whether herald is up.
    Up,
    /// herald's mark.
    Mark,
    /// The crab the page at the root shows.
    Crab,
    /// The root of the base, as `[server] root` answers it.
    Root,
    /// The archive of the first feed.
    Releases,
    /// The archive of the feed the path names.
    ReleasesOf,
    /// `WebFinger`.
    WebFinger,
    /// The instance's key set.
    KeySet,
    /// The links to `NodeInfo`.
    NodeInfoLinks,
    /// `NodeInfo`.
    NodeInfo,
    /// The inbox every actor shares.
    SharedInbox,
    /// An actor's document.
    Actor,
    /// An actor's inbox.
    ActorInbox,
    /// A Note of an actor's.
    Note,
    /// An actor's outbox.
    Outbox,
    /// An actor's followers.
    Followers,
    /// A feed of herald's own, as a peer reads it.
    Feed,
    /// The inbox of a source a peer pushes to.
    PeerInbox,
    /// An event an app posts of its project.
    EventPosted,
    /// Where an event an app posted stands.
    EventStanding,
    /// A request that carries a command to a destination.
    Interaction,
    /// A transaction a Matrix homeserver pushes.
    MatrixTransaction,
    /// Whether a Matrix user is herald's.
    MatrixUser,
    /// Whether a Matrix room is herald's.
    MatrixRoom,
    /// A Matrix homeserver asking whether it reaches herald.
    MatrixPing,
    /// A webhook of a GitHub App's.
    AppHook,
    /// A webhook of a forge source's.
    Hook,
    /// The page a person hands their Approve token on.
    HandOver,
    /// The token a person hands over.
    HandedOver,
    /// The status page.
    Status,
    /// The status page's JSON.
    StatusJson,
    /// The status page's stylesheet.
    StatusStyle,
    /// A sign-in begun by the forge's device flow.
    SignInByDevice,
    /// A sign-in by the device flow asked after.
    SignInDone,
    /// A sign-in begun by the forge's redirect.
    SignInByRedirect,
    /// The viewer the forge sent back.
    SignedIn,
    /// The database of the store a Worker keeps.
    Store,
}

impl Route {
    /// Every route.
    pub const ALL: [Self; 37] = [
        Self::Up,
        Self::Mark,
        Self::Crab,
        Self::Root,
        Self::Releases,
        Self::ReleasesOf,
        Self::WebFinger,
        Self::KeySet,
        Self::NodeInfoLinks,
        Self::NodeInfo,
        Self::SharedInbox,
        Self::Actor,
        Self::ActorInbox,
        Self::Note,
        Self::Outbox,
        Self::Followers,
        Self::Feed,
        Self::PeerInbox,
        Self::EventPosted,
        Self::EventStanding,
        Self::Interaction,
        Self::MatrixTransaction,
        Self::MatrixUser,
        Self::MatrixRoom,
        Self::MatrixPing,
        Self::AppHook,
        Self::Hook,
        Self::HandOver,
        Self::HandedOver,
        Self::Status,
        Self::StatusJson,
        Self::StatusStyle,
        Self::SignInByDevice,
        Self::SignInDone,
        Self::SignInByRedirect,
        Self::SignedIn,
        Self::Store,
    ];

    /// The method it answers; a `HEAD` is answered as its `GET` is, without
    /// the body.
    #[must_use]
    pub const fn method(self) -> Method {
        match self {
            Self::SharedInbox
            | Self::ActorInbox
            | Self::PeerInbox
            | Self::EventPosted
            | Self::Interaction
            | Self::MatrixPing
            | Self::AppHook
            | Self::Hook
            | Self::HandedOver
            | Self::SignInByDevice
            | Self::SignInDone
            | Self::Store => Method::Post,
            Self::MatrixTransaction => Method::Put,
            _ => Method::Get,
        }
    }

    /// The template of its path under `[server] base`.
    #[must_use]
    pub const fn template(self) -> &'static str {
        match self {
            Self::Up => HEALTH,
            Self::Mark => MARK,
            Self::Crab => CRAB,
            Self::Root => "/",
            Self::Releases => RELEASES,
            Self::ReleasesOf => "/releases/{feed}",
            Self::WebFinger => WEBFINGER,
            Self::KeySet => WELL_KNOWN,
            Self::NodeInfoLinks => NODEINFO_LINKS,
            Self::NodeInfo => NODEINFO,
            Self::SharedInbox => "/inbox",
            Self::Actor => "/users/{actor}",
            Self::ActorInbox => "/users/{actor}/inbox",
            Self::Note => "/users/{actor}/notes/{key}",
            Self::Outbox => "/users/{actor}/outbox",
            Self::Followers => "/users/{actor}/followers",
            Self::Feed => "/v1/feeds/{feed}",
            Self::PeerInbox => "/v1/inbox/{source}",
            Self::EventPosted => "/api/projects/{project}/events",
            Self::EventStanding => "/api/projects/{project}/events/{event}",
            Self::Interaction => "/interactions/{destination}",
            Self::MatrixTransaction => {
                "/matrix/{destination}/_matrix/app/v1/transactions/{transaction}"
            }
            Self::MatrixUser => "/matrix/{destination}/_matrix/app/v1/users/{user}",
            Self::MatrixRoom => "/matrix/{destination}/_matrix/app/v1/rooms/{room}",
            Self::MatrixPing => "/matrix/{destination}/_matrix/app/v1/ping",
            Self::AppHook => "/hooks/app/{app}",
            Self::Hook => "/hooks/{source}",
            Self::HandOver | Self::HandedOver => "/hand-over/{offer}/{capability}",
            Self::Status => PAGE,
            Self::StatusJson => JSON,
            Self::StatusStyle => STYLESHEET,
            Self::SignInByDevice => DEVICE,
            Self::SignInDone => DONE,
            Self::SignInByRedirect => REDIRECT,
            Self::SignedIn => SIGNED_IN,
            Self::Store => STORE,
        }
    }

    /// Whether `config` has it served, on a host that keeps the store's
    /// database itself where `keeps` says so (ADR-0119).
    #[must_use]
    pub fn served(self, config: &Config, keeps: bool) -> bool {
        let status = &config.status;
        let signing = match &status.access {
            StatusAccess::SignIn(sign_in) if status.serve => Some(sign_in),
            _ => None,
        };
        match self {
            Self::Root => !matches!(config.server.root, Root::Nothing),
            Self::Releases | Self::ReleasesOf => matches!(config.server.root, Root::Page { .. }),
            Self::Status | Self::StatusJson | Self::StatusStyle => status.serve,
            Self::SignInByDevice | Self::SignInDone => signing.is_some_and(|by| by.device),
            Self::SignInByRedirect | Self::SignedIn => signing.is_some_and(|by| by.redirect),
            Self::Store => keeps,
            _ => true,
        }
    }
}
