//! What `/` under herald's base answers, as `[server] root` says: herald's
//! own page, naming the host and linking only what it already serves to
//! anyone there, its discovery document and the feeds that document
//! lists where the host is the instance's domain, and each actor
//! WebFinger finds on it; a redirect; or no page. And herald's mark and
//! the crab the page shows (ADR-0141).

use std::collections::BTreeSet;

use herald_config::Root;
use herald_core::{allowed, media, status};
use herald_pages::{FRONT_HEADERS, Front, IMAGE_HEADERS, Listed};
use herald_ports::Store;
use lunarlight_clock::Clock;

use super::actors::actor;
use super::discovery::{feeds, instance};
use super::replies::{Answered, LOCATION, headed, missing, replied, text_reply, unmethodical};
use super::{Inbound, Serving};
use crate::acting::Found;

mod announced;
mod archive;

pub(super) use archive::{archived, asked};

/// The image `png`, herald's mark or its crab, served alike on every host.
pub(super) fn pictured(png: &'static [u8]) -> Answered {
    headed(replied(status::OK, media::PNG, png), &IMAGE_HEADERS)
}

/// The answer to `inbound` at `/`, as `[server] root` says.
pub(super) async fn rooted<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    match (&serving.config.server.root, inbound.method) {
        (Root::Nothing, _) => missing("such path"),
        (Root::Redirect(to), "GET") => headed(
            text_reply(status::SEE_OTHER, "herald answers this address elsewhere"),
            &[(LOCATION, to.as_str())],
        ),
        (Root::Page { entries }, "GET") => headed(
            replied(
                status::OK,
                media::HTML,
                front(serving, inbound, *entries).await.html(),
            ),
            &FRONT_HEADERS,
        ),
        (Root::Page { .. } | Root::Redirect(_), _) => unmethodical(allowed::GET),
    }
}

/// What the page shows on the host `inbound` asks: the instance's
/// discovery document, its feeds and their newest `entries` entries where
/// the host is the instance's domain, and each actor served there by a
/// route's own name.
async fn front<'a, S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'a, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
    entries: usize,
) -> Front<'a> {
    let host = inbound.host();
    let instance = instance(serving, host);
    let actors = served(serving, host).await;
    let domain = instance
        .map(|instance| instance.domain)
        .or_else(|| actors.first().map(|(domain, _)| *domain));
    let names = instance.map_or_else(Vec::new, |_| feeds(serving));
    let told = announced::told(serving, &names, entries).await;
    let feeds = instance.map_or_else(Vec::new, |instance| {
        names
            .iter()
            .map(|name| Listed {
                text: (*name).to_owned(),
                href: instance.feed(name),
            })
            .collect()
    });
    Front {
        base: &serving.config.server.base,
        domain,
        discovery: instance.map(|instance| instance.discovery()),
        feeds,
        actors: actors.into_iter().map(|(_, listed)| listed).collect(),
        told,
        status: serving.config.status.serve,
    }
}

/// Each actor a route names as its one actor on `host`, as WebFinger and
/// its document find it there, by its handle, with the domain from the
/// config it is served on.
async fn served<'a, S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'a, S, C, G, V, H, P, K>,
    host: &str,
) -> Vec<(&'a str, Listed)> {
    let named: BTreeSet<(&str, &str)> = serving
        .connected
        .routes
        .iter()
        .filter_map(|(route, _)| route.reached.federates())
        .filter(|federates| federates.domain() == host && federates.names("").is_none())
        .map(|federates| (federates.domain(), federates.actor()))
        .collect();
    let mut listed = Vec::new();
    for (domain, name) in named {
        if let Ok(Found::Acting(acting)) = actor(serving, name, host).await {
            listed.push((
                domain,
                Listed {
                    text: format!("@{name}@{domain}"),
                    href: acting.actor().id(),
                },
            ));
        }
    }
    listed
}
