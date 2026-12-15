//! `[server]` as the file writes it: how `herald server` listens, what it
//! takes on at once, and the keys inbound activities are checked with.

use std::num::NonZeroUsize;

use herald_core::{Duration, Inbound, Size};
use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

/// `[server]`: how `herald server` listens, and what it takes on at once.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Server")]
pub(crate) struct ServerFile {
    /// The address and port it listens on; `--listen` and `HERALD_LISTEN`
    /// take its place. "127.0.0.1:8080" where absent, for a reverse proxy
    /// in front of it.
    #[schemars(with = "Option<String>")]
    pub(crate) listen: Option<Spanned<String>>,
    /// The path every endpoint is served under, for a reverse proxy that
    /// serves herald beside other things, as "/herald"; the root where
    /// absent. herald's ActivityPub actors' ids are under it too, and so
    /// are its `/.well-known/` documents: the site serving the host's root
    /// forwards `/.well-known/herald`, `/.well-known/webfinger` and
    /// `/.well-known/nodeinfo` to them, as `herald doctor` notes.
    #[schemars(with = "Option<String>")]
    pub(crate) base: Option<Spanned<String>>,
    /// herald's public address as forges and platforms reach it, such as
    /// `https://herald.example`, with `base` after it where one is given:
    /// what a webhook herald registers points at. A setup command's `--url`
    /// takes its place.
    #[schemars(with = "Option<String>")]
    pub(crate) url: Option<Spanned<String>>,
    /// What `/` under `base` answers: `"page"` where absent, herald's own
    /// page, naming herald, telling the newest 10 entries its feeds list and
    /// linking only what the host already serves to anyone, its discovery
    /// document, feeds and actors; `{ entries = N }`, the page telling the
    /// newest `N`, from 0, links alone, to 80; `"none"`, a 404, as a path
    /// herald does not serve; or `{ redirect = "https://…" }`, a redirect to
    /// that address, HTTPS, or plain HTTP on a loopback host.
    #[schemars(with = "Option<RootFile>")]
    pub(crate) root: Option<Spanned<RootFile>>,
    /// How many pieces of work it does at once, each an announcement, an
    /// activity or a command a request leaves; 8 where absent.
    pub(crate) jobs: Option<NonZeroUsize>,
    /// How many pieces of work may wait for a place; a request leaving one
    /// while as many wait is answered 503. As many as `jobs` where absent.
    pub(crate) queue: Option<NonZeroUsize>,
    /// How many connections it holds at once; 256 where absent.
    pub(crate) connections: Option<NonZeroUsize>,
    /// The most an inbound request's body may hold; "1MiB" where absent,
    /// and at most "4MiB".
    #[schemars(with = "Option<Size>")]
    pub(crate) body: Option<Spanned<Size>>,
    /// How many actor documents it reads at once; 4 where absent.
    pub(crate) fetches: Option<NonZeroUsize>,
    /// How many autocompletions a session answers at once; one arriving
    /// while as many are answered is dropped. 4 where absent.
    pub(crate) completions: Option<NonZeroUsize>,
    /// How long a session a destination holds may take to open its
    /// connection, and, in the native binary, how long it hears nothing
    /// before it checks the connection is alive, and then as long again
    /// before it opens another; "30s" where absent.
    pub(crate) silence: Option<Duration>,
    /// The keys inbound activities are checked with.
    #[serde(default)]
    pub(crate) keys: KeysFile,
    /// What a signed inbound request may carry and still be checked.
    #[serde(default)]
    pub(crate) inbound: InboundFile,
    /// How long a request whose work found no place is asked to wait, in
    /// its `Retry-After`; "30s" where absent.
    pub(crate) busy_retry: Option<Duration>,
    /// How long a connection may take to send a request's headers; "30s"
    /// where absent.
    pub(crate) read: Option<Duration>,
    /// How long a connection is held at most, its one request answered;
    /// "90s", or `read` where that is longer, where absent; at least `read`.
    #[schemars(with = "Option<Duration>")]
    pub(crate) held: Option<Spanned<Duration>>,
    /// How long the server waits after a connection could not be accepted;
    /// "100ms" where absent.
    pub(crate) accept_pause: Option<Duration>,
    /// How a session a destination holds waits before it connects again.
    #[serde(default)]
    pub(crate) sessions: SessionsFile,
    /// How the work a request leaves keeps within its host's limits.
    #[serde(default)]
    pub(crate) work: WorkFile,
}

/// What `/` under the base answers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(rename = "Root")]
pub(crate) enum RootFile {
    /// `"page"` where absent, herald's own page, telling the newest 10
    /// entries its feeds list and linking only what the host already serves
    /// to anyone; or `"none"`, a 404, as a path herald does not serve.
    Named(RootName),
    /// herald's own page, telling as many of the newest entries its feeds
    /// list as this says.
    Page(PageFile),
    /// A `GET` of `/` sent on to another address, answered 303.
    Redirect(RedirectFile),
}

/// herald's own page at `/`, and how many entries it tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "RootPage")]
pub(crate) struct PageFile {
    /// How many of the newest entries the instance's feeds list the page
    /// tells, newest first, each with its notes: from 0, the page's links
    /// alone, to 80.
    #[schemars(range(max = crate::config::Root::ENTRIES_MOST))]
    pub(crate) entries: usize,
}

/// herald's own page at `/`, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[serde(rename = "RootName")]
pub(crate) enum RootName {
    /// herald's own page.
    Page,
    /// No page: a 404.
    None,
}

/// A redirect from `/` to another address.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "RootRedirect")]
pub(crate) struct RedirectFile {
    /// The address `/` is sent to, such as `https://herald.build`: HTTPS,
    /// or plain HTTP on a loopback host, naming no user.
    pub(crate) redirect: String,
}

/// `[server.work]`: how the work a request leaves keeps within its host's
/// limits. herald starts no send that could pass them, and the next run
/// sends what is left.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Work")]
pub(crate) struct WorkFile {
    /// How long the work may run after the answer; where absent, Cloudflare
    /// Workers' 30 seconds of `waitUntil` there, and unbounded on every
    /// other host.
    #[schemars(with = "Option<Duration>")]
    pub(crate) after: Option<Spanned<Duration>>,
    /// How much of `after`, and of a poll's `[run] deadline`, must be left
    /// for a source, an event or a send to start; "10s" where absent, and
    /// less than both.
    pub(crate) spare: Option<Duration>,
    /// The most outbound requests a request and the work it leaves may
    /// make, counted from when herald began answering it; where absent,
    /// Fastly Compute's 32 backend requests there (set 10 on a trial), and
    /// unbounded on every other host.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub(crate) requests: Option<Spanned<NonZeroUsize>>,
    /// How many of `requests` must be left for a send to start: the send,
    /// and the writes after it where the store writes over HTTP; 4 where
    /// absent, and fewer than `requests`.
    pub(crate) spare_requests: Option<usize>,
}

/// `[server.sessions]`: how a session a destination holds waits before it
/// connects again, each wait double the last up to the longest, and how old
/// a command one taken up again answers.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Sessions")]
pub(crate) struct SessionsFile {
    /// The first wait after a session fails to connect; "1s" where absent.
    pub(crate) first_wait: Option<Duration>,
    /// The longest wait between attempts; "1m" where absent, and at least
    /// `first_wait`.
    #[schemars(with = "Option<Duration>")]
    pub(crate) longest_wait: Option<Spanned<Duration>>,
    /// Whether each wait is between half of it and all of it, so sessions
    /// that failed together do not all connect again at once; true where
    /// absent.
    pub(crate) jitter: Option<bool>,
    /// How long ago a command a session taken up again answers may have
    /// been given; one given earlier is skipped and logged; "10m" where
    /// absent.
    pub(crate) stale: Option<Duration>,
}

/// `[server.inbound]`: what a signed inbound request may carry and still be
/// checked. Each bound may be at most four times its default, and doctor
/// names one set above it.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Inbound")]
pub(crate) struct InboundFile {
    /// How far a signed timestamp may lie from now, either way, before the
    /// request is taken for a replay; "5m" where absent, and at most "20m".
    #[schemars(with = "Option<Duration>")]
    pub(crate) replay_window: Option<Spanned<Duration>>,
    /// The most signatures a request may carry, each checked in turn; 4
    /// where absent, and at most 16.
    #[schemars(with = "Option<NonZeroUsize>", range(max = Inbound::MOST.signatures))]
    pub(crate) signatures: Option<Spanned<NonZeroUsize>>,
    /// The most headers one ActivityPub signature may cover; 16 where
    /// absent, at least the 4 it must cover, and at most 64.
    #[schemars(
        with = "Option<NonZeroUsize>",
        range(min = Inbound::LEAST_COVERED, max = Inbound::MOST.covered)
    )]
    pub(crate) covered: Option<Spanned<NonZeroUsize>>,
}

/// Where `herald server` keeps the keys inbound activities are checked with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[serde(rename = "KeyCache")]
pub(crate) enum KeyCacheFile {
    /// In memory, lost when the server stops.
    Memory,
    /// In the store, kept across restarts and shared by every instance.
    Store,
}

/// `[server.keys]`: the keys inbound activities are checked with.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Keys")]
pub(crate) struct KeysFile {
    /// Where they are kept: "memory", the default, or "store".
    #[schemars(with = "Option<KeyCacheFile>")]
    pub(crate) cache: Option<Spanned<KeyCacheFile>>,
    /// How long a key is used before its document is read again; 1h where
    /// absent.
    pub(crate) refresh_after: Option<Duration>,
    /// How long after a key is read an activity that does not hold under it
    /// is refused rather than having it read again; 1m where absent.
    pub(crate) reread_after: Option<Duration>,
    /// The most kept in memory, the one used longest ago forgotten first;
    /// 1024 where absent.
    pub(crate) most: Option<NonZeroUsize>,
    /// The most of a key's or an actor's document read; "256KiB" where
    /// absent, and at most that: a setting may only lower it.
    #[schemars(with = "Option<Size>")]
    pub(crate) document: Option<Spanned<Size>>,
}
