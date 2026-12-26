//! herald's Slack destination (ADR-0004).
//!
//! A bot posts each announcement with `chat.postMessage` in Block Kit: a
//! header with the title, a section in `mrkdwn`, its link and its mentions,
//! beside a plain-text fallback, with link unfurling off. The overflow
//! replies in the announcement's thread, the route's subscribers are
//! mentioned as `<@U…>`, the newest announcement is pinned, and each post
//! carries its markers in its message metadata (ADR-0011). An incoming
//! webhook only posts.

mod asked;
mod audience;
mod config;
mod domain;
mod first_run;
mod held;
mod identity;
mod interact;
mod interactions;
mod markers;
mod options;
mod pins;
mod post;
mod probe;
mod reach;
mod read;
mod request;
mod setup;
mod slack;
mod socket;
mod target;
mod web_api;

pub use audience::{ASKS, SCOPELESS, UNCHECKED};
pub use config::{KIND, SCHEME, SlackKind};
pub use domain::Domain;
pub use herald_chat::Untaken;
pub use herald_ports::Credential;
pub use interact::{
    Interacting, Received, Replying, SUBSCRIBE, UnreadCommand, accepted, acts_block,
    subscribe_block,
};
pub use interactions::{Interactions, Via};
pub use markers::SlackMarkers;
pub use options::{DestinationOptions, OrgShared, RouteOptions};
pub use slack::{MARKUP, Slack, profile};
pub use socket::{Ended, Enveloped, opened};
