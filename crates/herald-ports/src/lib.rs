//! The ports: the traits through which herald reaches everything outside its
//! core (ADR-0001).
//!
//! Every method answers a value or an error value, and every future is `Send`.
//! A driver on a single-threaded platform wraps its platform's futures to say
//! so.

mod clock;
mod credential;
mod crypto;
mod dyn_store;
mod erased;
mod heard;
mod http;
mod infer;
mod keyring;
mod kv;
mod learned;
mod markers;
mod operator;
mod outbound;
mod record_options;
mod retry;
mod scrub;
mod secret;
mod socket;
mod sql;
mod store;
mod stream;
mod timer;

pub use clock::Clock;
pub use credential::Credential;
pub use crypto::{CryptoError, Sealing, Signer, Verifier};
pub use dyn_store::{DynActions, DynActivity, DynLinkKeys, DynPulls, DynRecalls, DynStore};
pub use erased::{
    Boxed, DynHttp, DynKv, DynMarkers, DynSecrets, DynSigner, DynSql, DynTimer, DynVerifier,
    Erased, Owned,
};
pub use heard::{Heard, Noted, Passed, Requested, Stored, Touched};
pub use herald_core::Algorithm;
pub use http::{Base, Http, HttpError, Method, Request, Response, USER_AGENT, WithBody};
pub use infer::{Binding, DynInfer, Infer, InferError, Inference};
pub use keyring::{Keyring, KnownKey};
pub use kv::{Kv, KvError, Pair, Stamped, Versionstamp};
pub use learned::Learned;
pub use markers::{MarkedThread, Markers, MarkersError, marker};
pub use operator::{OPERATOR_TOKEN, OperatorToken};
pub use outbound::{Outbound, Proxy, Roots};
pub use record_options::RecordOptions;
pub use retry::Retry;
pub use scrub::{Kept, Scrubber};
pub use secret::{REDACTED, Secret, SecretError, SecretText, Secrets, Segment};
pub use socket::{Frame, Socket, Sockets};
pub use sql::{Answers, Changed, EXACT_INTEGER, Parameters, Sql, SqlError, Statement, Value};
pub use store::{
    Actions, Activity, Admitted, Announcements, Cursors, Decisions, Deliveries, Held, Inboxes,
    Keeper, Keeping, Ledger, LinkKeys, Notes, Outboxed, Pins, Positions, Published, Pulls, Recalls,
    Schedules, Store, StoreError, Subscriptions, Tokens, Unkept, Version, Versioned, Waiting,
    Written,
};
pub use stream::{
    CLEARTEXT, Dial, Fenced, Opening, Stream, Streams, UNSTREAMED, Unstreamed, loopback,
};
pub use timer::Timer;
