//! `[server]`: how `herald server` listens, what it takes on at once, and
//! how the work a request leaves keeps within its host's limits.

use std::num::NonZeroUsize;

use herald_core::Inbound;
use jiff::SignedDuration;

use super::KeyCache;

/// How `herald server` listens, and what it takes on at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// The address it listens on.
    pub listen: String,
    /// The path every endpoint is served under, as `/herald`; empty where
    /// they are served at the root.
    pub base: String,
    /// herald's public address, where the config gives it.
    pub url: Option<String>,
    /// What `/` under `base` answers.
    pub root: Root,
    /// How many pieces of work it does at once.
    pub jobs: usize,
    /// How many pieces of work may wait for a place; a request leaving one
    /// while as many wait is answered 503.
    pub queue: usize,
    /// How many connections it holds at once.
    pub connections: usize,
    /// The most bytes an inbound request's body may hold.
    pub body: usize,
    /// How many actor documents it reads at once.
    pub fetches: NonZeroUsize,
    /// How many autocompletions a session answers at once; one arriving
    /// while as many are answered is dropped.
    pub completions: usize,
    /// How long a session a destination holds may take to open its
    /// connection, and, in the native binary, how long it hears nothing
    /// before it checks the connection is alive, and then as long again
    /// before it opens another.
    pub silence: SignedDuration,
    /// Where the keys inbound activities are checked with are kept.
    pub keys: KeyCache,
    /// How long a key is used before its document is read again.
    pub keys_refreshed: SignedDuration,
    /// How long after a key is read an activity that does not hold under it
    /// is refused rather than having it read again.
    pub keys_reread: SignedDuration,
    /// The most keys kept in memory.
    pub keys_most: usize,
    /// What a signed inbound request may carry and still be checked.
    pub inbound: Inbound,
    /// How long a request whose work found no place is asked to wait.
    pub busy_retry: SignedDuration,
    /// How long a connection may take to send a request's headers.
    pub read: SignedDuration,
    /// How long a connection is held at most, its one request answered.
    pub held: SignedDuration,
    /// How long the server waits after a connection could not be accepted.
    pub accept_pause: SignedDuration,
    /// How a session a destination holds connects again, and how old a
    /// command one taken up again answers.
    pub sessions: HeldSessions,
    /// How the work a request leaves keeps within its host's limits.
    pub work: Work,
}

/// What `/` under the base answers (ADR-0141).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// herald's own page, telling as many of the newest entries the
    /// instance's feeds list as `entries` says, and linking only what the
    /// host already serves to anyone.
    Page {
        /// How many of the newest entries it tells; none, its links alone.
        entries: usize,
    },
    /// Nothing: a 404, as a path herald does not serve.
    Nothing,
    /// A redirect to this address.
    Redirect(String),
}

impl Root {
    /// How many entries the page tells where the config says nothing.
    pub const ENTRIES: usize = 10;
    /// The most entries the page may tell: a feed's longest page.
    pub const ENTRIES_MOST: usize = herald_peers::feed::PAGE_MOST;
}

impl Default for Root {
    fn default() -> Self {
        Self::Page {
            entries: Self::ENTRIES,
        }
    }
}

/// How the work a request leaves keeps within its host's limits: herald
/// starts no send that could pass them, and the next run sends what is
/// left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    /// How long the work may run after the answer, where the config bounds
    /// it; the host's own limit where it does not.
    pub after: Option<SignedDuration>,
    /// How much of `after`, and of a poll's deadline, must be left for a
    /// send to start.
    pub spare: SignedDuration,
    /// The most outbound requests a request and its work may make, where
    /// the config bounds it; the host's own limit where it does not.
    pub requests: Option<NonZeroUsize>,
    /// How many of `requests` must be left for a send to start.
    pub spare_requests: usize,
}

impl Work {
    /// How much time must be left for a send to start where the config
    /// says nothing.
    pub(crate) const SPARE: SignedDuration = SignedDuration::from_secs(10);
    /// How many requests must be left for a send to start where the config
    /// says nothing.
    pub(crate) const SPARE_REQUESTS: usize = 4;
}

impl Default for Work {
    fn default() -> Self {
        Self {
            after: None,
            spare: Self::SPARE,
            requests: None,
            spare_requests: Self::SPARE_REQUESTS,
        }
    }
}

/// How a session a destination holds connects again: the first wait,
/// doubled each time it is not taken up, up to the longest; and how old a
/// command a session taken up again answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldSessions {
    /// The first wait after a session fails to connect.
    pub first_wait: SignedDuration,
    /// The longest wait between attempts.
    pub longest_wait: SignedDuration,
    /// Whether each wait is between half of it and all of it, so sessions
    /// that failed together do not all connect again at once.
    pub jitter: bool,
    /// How long ago a command a session taken up again answers may have
    /// been given; one given earlier is skipped.
    pub stale: SignedDuration,
}

impl HeldSessions {
    /// The first wait where the config says nothing.
    pub(crate) const FIRST_WAIT: SignedDuration = SignedDuration::from_secs(1);
    /// The longest wait where the config says nothing.
    pub(crate) const LONGEST_WAIT: SignedDuration = SignedDuration::from_mins(1);
    /// How old a command may be where the config says nothing.
    pub const STALE: SignedDuration = SignedDuration::from_mins(10);
}

impl Default for HeldSessions {
    fn default() -> Self {
        Self {
            first_wait: Self::FIRST_WAIT,
            longest_wait: Self::LONGEST_WAIT,
            jitter: true,
            stale: Self::STALE,
        }
    }
}

impl Server {
    /// Where `herald server` listens where the config names nowhere: this
    /// machine alone, as a reverse proxy in front of it reaches it.
    pub const LISTEN: &str = "127.0.0.1:8080";
    /// How many pieces of work it does at once where the config says
    /// nothing.
    pub(crate) const JOBS: usize = 8;
    /// How many connections it holds at once where the config says nothing.
    pub(crate) const CONNECTIONS: usize = 256;
    /// The most bytes a body may hold where the config says nothing: 1 MiB.
    pub const BODY: usize = 1 << 20;
    /// The most bytes a config may let a body hold: four times the default.
    pub const BODY_MOST: usize = Self::BODY * 4;
    /// How many actor documents it reads at once where the config says
    /// nothing.
    pub(crate) const FETCHES: NonZeroUsize = NonZeroUsize::new(4).unwrap();
    /// How many autocompletions a session answers at once where the config
    /// says nothing.
    pub(crate) const COMPLETIONS: usize = 4;
    /// How long a key is used before it is read again where the config says
    /// nothing.
    pub(crate) const KEYS_REFRESHED: SignedDuration = SignedDuration::from_hours(1);
    /// How long after a key is read an activity that does not hold under it
    /// is refused, where the config says nothing.
    pub(crate) const KEYS_REREAD: SignedDuration = SignedDuration::from_mins(1);
    /// The most keys kept in memory where the config says nothing.
    pub(crate) const KEYS_MOST: usize = 1024;
    /// How long a session's connection may take to open, and hears
    /// nothing before it is checked, where the config says nothing.
    pub const SILENCE: SignedDuration = SignedDuration::from_secs(30);
    /// How long a connection may take to send a request's headers, and then
    /// its body.
    pub const READ: SignedDuration = SignedDuration::from_secs(30);
    /// How long a connection is held at most, its one request answered.
    pub const HELD: SignedDuration = SignedDuration::from_secs(90);
    /// How long a request whose work found no place is asked to wait where
    /// the config says nothing.
    pub(crate) const BUSY_RETRY: SignedDuration = SignedDuration::from_secs(30);
    /// How long the server waits after a connection could not be accepted
    /// where the config says nothing.
    pub(crate) const ACCEPT_PAUSE: SignedDuration = SignedDuration::from_millis(100);
}

impl Server {
    /// Whether the keys inbound activities are checked with are kept in the
    /// store, rather than in memory.
    #[must_use]
    pub fn keys_in_store(&self) -> bool {
        self.keys == KeyCache::Store
    }
}

impl Default for Server {
    fn default() -> Self {
        Self {
            listen: Self::LISTEN.to_owned(),
            base: String::new(),
            url: None,
            root: Root::default(),
            jobs: Self::JOBS,
            queue: Self::JOBS,
            connections: Self::CONNECTIONS,
            body: Self::BODY,
            fetches: Self::FETCHES,
            completions: Self::COMPLETIONS,
            silence: Self::SILENCE,
            keys: KeyCache::Memory,
            keys_refreshed: Self::KEYS_REFRESHED,
            keys_reread: Self::KEYS_REREAD,
            keys_most: Self::KEYS_MOST,
            inbound: Inbound::DEFAULT,
            busy_retry: Self::BUSY_RETRY,
            read: Self::READ,
            held: Self::HELD,
            accept_pause: Self::ACCEPT_PAUSE,
            sessions: HeldSessions::default(),
            work: Work::default(),
        }
    }
}
