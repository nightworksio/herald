//! The operator's status page on the server (ADR-0099): whether it is
//! served, who may read it, and how much it shows.

use std::net::IpAddr;
use std::num::NonZeroUsize;

use herald_core::{SecretRef, SourceName};
use jiff::SignedDuration;

/// The operator's status page on the server (ADR-0099).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// Whether the server serves it.
    pub serve: bool,
    /// Who may read it.
    pub access: StatusAccess,
    /// The SHA-256 of each token that reads its JSON, in lowercase hex.
    pub tokens: Vec<String>,
    /// How many entries it shows, newest first.
    pub most: NonZeroUsize,
}

impl Status {
    /// How many entries it shows where the config says nothing.
    pub const MOST: NonZeroUsize = NonZeroUsize::new(200).unwrap();
    /// The most entries it may show: a day's entries where `[store]
    /// activity.most` is absent.
    pub const MOST_ALLOWED: usize = herald_core::ActivityBounds::MOST;
}

impl Default for Status {
    fn default() -> Self {
        Self {
            serve: false,
            access: StatusAccess::Link,
            tokens: Vec::new(),
            most: Self::MOST,
        }
    }
}

/// Who may read the status page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusAccess {
    /// A link signed under a key of the page's own.
    Link,
    /// The viewer an authenticating proxy names.
    Proxy(StatusProxy),
    /// The forge's sign-in.
    SignIn(StatusSignIn),
}

/// The forge's sign-in to the status page: the forge source it is through,
/// its client, the flows the page offers, and how long a viewer stays
/// signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusSignIn {
    /// The forge source viewers sign in through.
    pub source: SourceName,
    /// The OAuth client id.
    pub client_id: String,
    /// The secret holding the client secret, where the redirect is offered.
    pub client_secret: Option<SecretRef>,
    /// The forge's web root, where the config names one.
    pub web: Option<String>,
    /// Whether the device flow is offered.
    pub device: bool,
    /// Whether the forge's web redirect is offered.
    pub redirect: bool,
    /// How long a viewer stays signed in.
    pub signed_in_for: SignedDuration,
}

impl StatusSignIn {
    /// How long a viewer stays signed in where the config says nothing.
    pub const SIGNED_IN_FOR: SignedDuration = SignedDuration::from_hours(1);
    /// The shortest a viewer may stay signed in.
    pub const SIGNED_IN_LEAST: SignedDuration = SignedDuration::from_mins(5);
    /// The longest a viewer may stay signed in.
    pub const SIGNED_IN_MOST: SignedDuration = SignedDuration::from_hours(24);
}

/// The authenticating proxy in front of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusProxy {
    /// The header it names the viewer in.
    pub header: String,
    /// The address of each proxy.
    pub from: Vec<IpAddr>,
}
