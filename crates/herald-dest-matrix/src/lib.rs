//! herald's Matrix destination (ADR-0004).
//!
//! A bot account posts each announcement into a room as an `m.room.message`
//! with a plain body and sanitised HTML, under a transaction id derived from
//! the never-twice key, so a retried request is applied once by the
//! homeserver itself. The overflow joins the announcement's thread, the
//! route's subscribers are mentioned through `m.mentions`, the newest
//! announcement is pinned through the room's pinned events, and each post
//! carries its markers in a namespaced field of its content.

mod asked;
mod audience;
mod config;
mod declared;
mod first_run;
mod held;
mod interact;
mod interactions;
mod markers;
mod matrix;
mod options;
mod pins;
mod post;
mod probe;
mod reach;
mod read;
mod request;
mod setup;
mod target;

pub use audience::ASKS;
pub use config::{KIND, MatrixKind, SCHEME};
pub use herald_chat::Untaken;
pub use interact::{Heard, Interacting, Named, Replying, Synced, UnreadTransaction, accepted};
pub use interactions::{Interactions, Via};
pub use markers::MatrixMarkers;
pub use matrix::{MARKUP, Matrix, profile};
pub use options::{DestinationOptions, RouteOptions};
