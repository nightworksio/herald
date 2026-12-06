//! What a kind of destination, source or store is to herald (ADR-0001): the
//! traits each kind's crate implements, so flows, config and composition
//! reach every kind through them and name none.

mod approve_bot;
mod approve_token;
mod credential;
mod destination;
mod federates;
mod feeding;
mod first_run;
mod interacts;
mod itself;
mod job;
mod kind;
mod merging;
mod opening;
mod permit;
mod placement;
mod pulling;
mod pushing;
mod queue;
mod reach;
mod rerunning;
mod session;
mod setup;
mod source;
mod stand_in;
mod store;
mod viewing;

pub use approve_bot::{BotApprover, BotApproving, MOST_COMMITS};
pub use approve_token::{HandOver, Lifetime, TokenApprover, TokenApproving, WARN};
pub use credential::{Credential, Minted};
pub use destination::{Carried, Checking, Destination, DestinationConfig, UNREAD};
pub use federates::{Activity, Federates, Inboxes};
pub use feeding::{Fed, Feeding};
pub use first_run::{Answer, Ask, FirstRun, Key, Lands, Variant, Written};
pub use interacts::{
    Endpoint, Interacted, Interacts, Post, Read, Replying, Said, Vouched, Vouching, optional,
};
pub use itself::Itself;
pub use job::{Access, Entry, Grant, JOB_TOKEN_DOCS, Job, JobPermission, PERMISSIONS_DOCS};
pub use kind::{DestinationKind, Fault, Inherited, Placing};
pub use merging::{
    Answered, Branched, Candidate, Done, EnterAsked, Entered, Gesture, Holds, Marked, Merge,
    MergeAsked, MergeReader, MergeWriter, Merging, Methods, Proved, Queued, RuleAsked, TakenBack,
    UNCHATTED, UNRULED, Unmerged, WRITERS_UNSAID, WriteWith, Writers, WritingApp,
};
pub use opening::{
    GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_TOKEN, GITHUB_WORKFLOW_REF, KvAt, Local, Opened,
    Opening, SqlAt, UNMINTED, unopened,
};
pub use permit::{
    Call, Decision, Declared, Host, PINS, Permit, SECRET_URL, Setting, UNDOCUMENTED, When, call,
    declares,
};
pub use placement::{Placed, Placement};
pub use pulling::{Instance, Origin, Peering, PublicKey, Pull, Pulling, Receive, Trust, Unpulled};
pub use pushing::{IdTokens, Peered, Presented, Proving, Pushed, Pushing};
pub use queue::{
    Asked, BaseFound, Codeowning, Found, MOST_OPEN, MOST_PULLS, Most, Plan, Queue, QueueCost,
    QueueRead, Relisted, Scope, Teamed,
};
pub use reach::{
    Audience, Posts, Probe, Probing, Reach, Reached, Recorded, Signing, Telling, UNADVISED,
    UnreadPosts,
};
pub use rerunning::{
    Approval, Approver, Device, Granted, OpenPull, Polled, Rerunner, RunNow, SignIn, SignsIn,
    UNSIGNED, UNWRITTEN, WriteCredential,
};
pub use session::{Connect, Effect, Session};
pub use setup::{Made, Served, Setup, SetupNeeds, SetupStep, SetupTask};
pub use source::{
    Bound, Changed, Expand, Expanded, Hooked, Installation, Installed, Poll, Polling, Probed,
    Registered, Registering, Remembers, Rounded, Source, SourceConfig, SourceKind, Standing,
    Unlisted, Unpolled, each_polled,
};
pub use stand_in::{StandIn, address, digits, domain, hex, named};
pub use store::{
    Binding, ConfiguredStore, Fronted, Offer, STORE_TOKEN, StoreApp, StoreConfig, StoreKind,
};
pub use viewing::{Authorizing, Exchanging, UNVIEWED, Viewer, Viewing};
