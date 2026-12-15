//! `herald.toml` read into typed config (ADR-0006).
//!
//! Loading parses the file, reads each section into the types its source,
//! destination or store defines, resolves every name, compiles every
//! template, and dry-renders each route's templates against sample events.
//! Every error in the file is reported in one pass, by line, column and key,
//! with what to write instead.

mod config;
mod destined;
mod error;
mod example;
mod file;
mod files;
mod granted;
mod kinds;
mod layers;
mod load;
mod merging;
mod models;
mod needs;
mod off;
mod oidc;
mod peers;
mod people;
mod presets;
mod reference;
mod samples;
mod schema;
mod shipped;
mod status;
mod unfilled;
mod uses;
mod variables;
mod views;

/// The name of herald's config file, as each driver reads it where it is
/// not named.
pub const CONFIG: &str = "herald.toml";

pub use config::{
    Announce, App, Cli, Config, Doctor, Federation, GithubApp, Guard, HeldSessions, KeyCache,
    Level, Log, LogFormat, Pages, Root, RouteConfig, Run, Schedule, Server, Work,
};
pub use destined::{ANNOUNCING, announcing, destined};
pub use error::{ConfigError, Errors};
pub use files::{Allowed, Astray, FILES_ALLOWED, Files, Reach, UNCONTAINED, Unread, Within};
pub use granted::{Granted, Grantee, Ungranted, granted};
pub use herald_kinds::{ConfiguredStore, Destination, Placed, Source};
pub use kinds::{Kinds, PresetOptions};
pub use layers::Layers;
pub use load::{Tables, expansion, load, load_with, tables};
pub use merging::MergeQueue;
pub use models::{MOST_ASKED, ModelConfig, Task};
pub use needs::{By, Need, Needs, Role, needs};
pub use off::Off;
pub use oidc::{Oidc, Replay, Taking};
pub use peers::{Peer, Rotation};
pub use people::{MOST_PEOPLE, People, Person, Unmentioned};
pub use presets::{Lands, Parameter, Preset, SHIPPED, SHIPPED_PREFIX, shipped};
pub use reference::reference;
pub use samples::{SAMPLED, Sample, sample_boards, sample_origin, sampled, samples, samples_from};
pub use schema::schema;
pub use shipped::{KIND_TEMPLATES, KindTemplate, kind_template};
pub use status::{Status, StatusAccess, StatusProxy, StatusSignIn};
pub use unfilled::{Holder, Unfilled, placeholder};
pub use uses::Uses;
pub use variables::Variable;
pub use views::{
    BUILT_IN_VIEW, DEQUEUED_TEMPLATE, NUDGE_TEMPLATE, QUEUE_TEMPLATE, READINESS_TEMPLATE,
    RECALL_TEMPLATE, RERUN_TEMPLATE, Report, Rule, ViewConfig, ViewMode,
};
