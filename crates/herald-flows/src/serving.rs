//! Every request `herald server` and the serverless drivers take, answered:
//! the router, forge webhooks, the HTTP API for apps, herald's ActivityPub
//! actors, the replies they give, and the work they leave.

use herald_config::Config;

use crate::announce::Ports;
use crate::merging::Handing;
use crate::prepare::Connected;
use crate::verification::{Admission, Keys};

mod actors;
mod apps;
pub(crate) mod discovery;
mod feeds;
mod front;
mod handing;
mod inbox;
mod jobs;
mod replies;
mod router;
mod routes;
mod status_page;
mod status_sign_in;
mod store;
mod webhooks;

pub use jobs::{
    Did, Interacted, Job, Member, Pressing, Withheld, Worked, unplaced, unworked, work,
};
pub use replies::{Answered, Reply, busy, refusal, unrouted, untaken};
pub(crate) use replies::{missing, refused, replied, unmethodical, unread};
pub use router::answer;
pub(crate) use routes::HOOKS;
pub use routes::{HEALTH, Route};
pub use webhooks::Webhooks;

/// An inbound HTTP request, as a driver hands it over.
#[derive(Debug, Clone, Copy)]
pub struct Inbound<'a> {
    /// The method, in capitals.
    pub method: &'a str,
    /// The path, without its query.
    pub path: &'a str,
    /// The query, without its `?`, where there is one.
    pub query: Option<&'a str>,
    /// Each header, as its name and value.
    pub headers: &'a [(&'a str, &'a str)],
    /// The raw body.
    pub body: &'a [u8],
    /// The address the request came from, where the host names it.
    pub peer: Option<std::net::IpAddr>,
}

impl Inbound<'_> {
    /// The value of the header `name`, in any case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named.eq_ignore_ascii_case(name))
            .map(|(_, value)| *value)
    }

    /// The method the request is answered as: a `HEAD` as the `GET` whose
    /// body its host leaves out.
    pub(crate) fn asked(&self) -> &str {
        match self.method {
            "HEAD" => "GET",
            method => method,
        }
    }

    fn host(&self) -> &str {
        self.header("host").unwrap_or_default()
    }
}

/// What a request is answered through.
pub struct Serving<'a, S, C, G, V, H, P, K> {
    /// The config.
    pub config: &'a Config,
    /// Every route and source, connected.
    pub connected: &'a Connected<H>,
    /// The store, the clock and the signer.
    pub ports: &'a Ports<'a, S, C, G>,
    /// What checks signatures.
    pub verifier: &'a V,
    /// What reads actor documents, on any public address.
    pub public: &'a P,
    /// Where the keys activities are checked with are kept.
    pub keys: &'a Keys<'a, K>,
    /// The secret each forge source's webhooks are signed with.
    pub webhooks: &'a Webhooks,
    /// Whether a request's delivery is let through once, or again.
    pub admission: Admission,
    /// What steps the merge queues this run takes the steps of: those with
    /// `applied_by = "server"` as a webhook wakes them on the host serving
    /// herald's endpoint, and a merge round's; none on every other run,
    /// which then reads no merge queue's write credential.
    pub merging: Option<&'a Handing<'a, H>>,
    /// What a press that signs in at the forge reaches, where this host
    /// reads write credentials for presses: none on a host that does not,
    /// which then refuses such a press (ADR-0098).
    pub pressing: Option<&'a crate::Presses<'a, H>>,
    /// The database of the store a Worker keeps, served at `/store`
    /// to a token `[store] tokens` holds so the CLI reaches the store
    /// through it, where this run serves it: none on every other run
    /// (ADR-0119).
    pub served: Option<herald_records::Served<'a>>,
}
