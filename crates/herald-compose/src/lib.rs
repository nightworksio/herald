//! What every herald driver composes (ADR-0017): the config's store
//! reached over the ports a [`Host`] gives, and every route, source and
//! destination connected, to answer requests, do the work they leave, and
//! run each scheduled round. It names no runtime: the native binary, the
//! wasm module, the WASI component and Fastly Compute each give it their
//! ports.

pub use herald_lunarlight as lunarlight;

mod answer;
mod capped;
mod composed;
#[cfg(any(test, feature = "conformance"))]
mod conformance;
mod counted;
pub mod gallery;
mod host;
mod host_request;
mod hosting;
mod kinds;
mod log;
pub mod preview;
mod public;
mod reach;
mod reaching;
mod records;
pub mod security;
pub mod told;

pub use answer::{Answer, Left};
pub use capped::Capped;
pub use composed::{Composed, ServingOn, Through};
#[cfg(any(test, feature = "conformance"))]
pub use conformance::{
    CONFORMANCE_EMPTY, CONFORMANCE_SECRET, CONFORMANCE_VAR, CONFORMS, host_conformance,
};
pub use counted::Counted;

/// Whether this build asks the models a config's tasks name, as its
/// `models` feature says; without it every task answers unknown. Of the
/// release artefacts, the Worker's models archive alone is built with it
/// (ADR-0057, ADR-0131).
pub const ASKS_MODELS: bool = cfg!(feature = "models");
pub use herald_kinds::{KvAt, SqlAt};
pub use host::{Host, UNOFFERED, Unoffered, plain, unbound};
pub use host_request::HostRequest;
pub use hosting::{Artefact, HOUSEKEPT, Hosting, POLLED};
pub use kinds::kinds;
pub use log::{LOG_FORMAT, LOG_LEVEL, Log, Told, format as log_format, level as log_level};
pub use public::{public, reachable};
pub use reach::{Reach, ReachError, SocketReach, unqueried};
pub use reaching::{EGRESS_GUARDED, Reaching, asked_query, public_address};
pub use records::{GITHUB_REPOSITORY, GITHUB_TOKEN, OpenedRecords, Opener, Served, reached};
