//! The pages herald serves, rendered with no I/O: the operator's status
//! page, what herald did with each event and each press, newest first, as
//! HTML with no script, as versioned JSON and with its own stylesheet
//! (ADR-0099); and the page at the root of its base, with herald's mark
//! and crab (ADR-0141). Each is served with headers that keep it unframed and
//! unreferred.

use std::collections::BTreeSet;

use herald_core::{ActivityDay, Happened, Happening, RefusedRequests, Routed, UNROUTED};
use jiff::Timestamp;
use serde::Serialize;

mod front;
mod html;
mod link;
mod proxy;
mod sign_in;

pub use front::{
    Archive, CRAB, CRAB_PNG, FRONT_HEADERS, Front, IMAGE_HEADERS, Listed, MARK, MARK_PNG, RELEASES,
    Told, archived,
};
pub use html::escaped;
pub use link::{LINK_LASTS, LINK_PURPOSE, Link};
pub use proxy::{Unproxied, proxied};
pub use sign_in::{
    COOKIE, DEVICE, DONE, Held, Linked, MOST_COOKIE, PENDING_PURPOSE, Pending, REDIRECT, SIGNED_IN,
    VIEWED_PURPOSE, Viewed, carried, ended, named,
};

/// Where the page is served, under the server's base.
pub const PAGE: &str = "/status";

/// Where the page's JSON is served, under the server's base.
pub const JSON: &str = "/status.json";

/// Where the page's stylesheet is served, under the server's base.
pub const STYLESHEET: &str = "/status.css";

/// The page's stylesheet as the page links it, beside the page.
pub const LINKED: &str = "status.css";

/// The version of the JSON's shape.
pub const VERSION: u32 = 1;

/// The media type of the stylesheet.
pub const CSS: &str = "text/css; charset=utf-8";

/// The headers every reply at the page's paths carries where the page is
/// read by link or through a proxy: no form posts anywhere.
pub const HEADERS: [(&str, &str); 6] = headers(
    "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
);

/// The headers every reply at the page's paths carries where the page is
/// read by sign-in: a form posts to herald alone.
pub const SIGN_IN_HEADERS: [(&str, &str); 6] = headers(
    "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
);

/// The headers a reply at the page's paths carries, its content security
/// policy `policy`.
pub(crate) const fn headers(policy: &'static str) -> [(&'static str, &'static str); 6] {
    [
        ("content-security-policy", policy),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("cross-origin-resource-policy", "same-origin"),
    ]
}

/// The page's stylesheet.
pub const STYLE: &str = include_str!("status.css");

/// What the page shows: the newest entries of the activity record, how
/// many it leaves out, and the requests refused before they were read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    /// The version of its JSON's shape.
    pub version: u32,
    /// When it was made.
    pub at: Timestamp,
    /// The entries shown, newest first.
    pub entries: Vec<Entry>,
    /// How many older entries the record keeps that it does not show.
    pub unshown: usize,
    /// How many more entries the record counted on busy days but did not
    /// keep.
    pub uncounted: u64,
    /// The requests refused before they were read, by where they were
    /// sent and why.
    pub refused: Vec<Refused>,
}

/// One entry: when, in which run, and what herald did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// When.
    pub at: Timestamp,
    /// The run, as `herald status` names it.
    pub run: &'static str,
    /// What herald did.
    #[serde(flatten)]
    pub did: Did,
}

/// What an entry tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Did {
    /// An event announced to the routes that take it.
    Event(Event),
    /// A press of a button that acts, naming no presser.
    Press(Press),
}

/// An event, by the names herald keeps of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    /// Its source.
    pub source: String,
    /// Its kind.
    pub kind: String,
    /// Its identity.
    pub identity: String,
    /// Its project.
    pub project: String,
    /// Whether the source does not say it is public.
    pub private: bool,
    /// What each route did with it; none where no route took it.
    pub routes: Vec<Route>,
}

/// What one route did with an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Route {
    /// The route's id.
    pub route: String,
    /// Its outcome, as `herald status --outcome` names it.
    pub outcome: &'static str,
    /// Its outcome in words.
    pub said: String,
    /// How many steps the run landed.
    pub steps: u32,
}

/// A press, by its verb, where it was pressed and how it was answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Press {
    /// The destination it was pressed on.
    pub destination: String,
    /// The button's verb.
    pub verb: &'static str,
    /// The pull request it acts on, where its offer is kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull: Option<Pull>,
    /// How it was answered.
    pub answer: &'static str,
}

/// A pull request a press acts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pull {
    /// Its forge's host.
    pub host: String,
    /// Its repository.
    pub repository: String,
    /// Its number.
    pub number: u64,
}

/// How many requests to one place were refused for one reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refused {
    /// What they were sent to, by the config's name for it.
    pub to: String,
    /// Why, as `herald status --outcome` names it.
    pub why: &'static str,
    /// How many.
    pub count: u64,
    /// When the last of them was.
    pub last: Timestamp,
}

impl Page {
    /// The page of `days` at `at`: their newest `most` entries, and the
    /// requests refused on them.
    #[must_use]
    pub fn of(days: &[ActivityDay], at: Timestamp, most: usize) -> Self {
        let mut refused = ActivityDay::default();
        for refusals in days.iter().flat_map(|day| &day.refused) {
            refused.refusing((&refusals.to, refusals.why), refusals.count, refusals.last);
        }
        Self {
            uncounted: days.iter().map(|day| day.more).sum(),
            refused: refused.refused.iter().map(refusal).collect(),
            ..Self::shown(days, (at, most), |_| true)
        }
    }

    /// The page of `days` at `at` a signed-in viewer is shown: their
    /// newest `most` entries, each a press or an event that [`named`] by
    /// `forged` says is of a repository `viewed` administers, and nothing
    /// that names no repository, so no refused request and no count of
    /// entries not kept.
    #[must_use]
    pub fn viewed(
        days: &[ActivityDay],
        (at, most): (Timestamp, usize),
        (viewed, forged): (&Viewed, &BTreeSet<String>),
    ) -> Self {
        Self::shown(days, (at, most), |happened| {
            named(happened, forged)
                .is_some_and(|(host, repository)| viewed.administers(host, repository))
        })
    }

    /// The page of the newest `most` entries of `days` that `shows` keeps,
    /// at `at`, with no refused request and no count of entries not kept.
    fn shown(
        days: &[ActivityDay],
        (at, most): (Timestamp, usize),
        shows: impl Fn(&Happened) -> bool,
    ) -> Self {
        let mut happened: Vec<&Happened> = days
            .iter()
            .flat_map(|day| &day.entries)
            .filter(|entry| shows(entry))
            .collect();
        happened.sort_by_key(|entry| std::cmp::Reverse(entry.at));
        let unshown = happened.len().saturating_sub(most);
        Self {
            version: VERSION,
            at,
            entries: happened.into_iter().take(most).map(entry).collect(),
            unshown,
            uncounted: 0,
            refused: Vec::new(),
        }
    }

    /// The page as JSON.
    #[must_use]
    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The page as HTML, its stylesheet at `stylesheet`.
    #[must_use]
    pub fn html(&self, stylesheet: &str) -> String {
        html::page(self, stylesheet)
    }
}

/// `happened` as the page shows it.
fn entry(happened: &Happened) -> Entry {
    let did = match &happened.did {
        Happening::Event {
            source,
            identity,
            kind,
            project,
            routes,
            ..
        } => Did::Event(Event {
            source: source.clone(),
            kind: kind.clone(),
            identity: identity.clone(),
            project: project.clone(),
            private: !happened.public(),
            routes: routes.iter().map(route).collect(),
        }),
        Happening::Press {
            destination,
            verb,
            pull,
            answer,
            ..
        } => Did::Press(Press {
            destination: destination.clone(),
            verb: verb.name(),
            pull: pull.as_ref().map(|pull| Pull {
                host: pull.host.clone(),
                repository: pull.repository.clone(),
                number: pull.number,
            }),
            answer: answer.name(),
        }),
    };
    Entry {
        at: happened.at,
        run: happened.run.name(),
        did,
    }
}

fn route(routed: &Routed) -> Route {
    Route {
        route: routed.route.clone(),
        outcome: routed.outcome.name(),
        said: routed.said(),
        steps: routed.steps,
    }
}

fn refusal(refused: &RefusedRequests) -> Refused {
    Refused {
        to: refused.to.clone(),
        why: refused.why.name(),
        count: refused.count,
        last: refused.last,
    }
}

impl Event {
    /// What came of it in words: what each route did, or that no route
    /// took it.
    fn outcomes(&self) -> Vec<String> {
        if self.routes.is_empty() {
            return vec![UNROUTED.to_owned()];
        }
        self.routes
            .iter()
            .map(|route| format!("{}: {}", route.route, route.said))
            .collect()
    }
}

#[cfg(test)]
mod tests;
