//! Where each request goes: the paths herald serves under its base, and the
//! part of the server that answers each.

use herald_core::{allowed, status};
use herald_kinds::Endpoint;
use herald_pages::{CRAB, CRAB_PNG, MARK, MARK_PNG};
use herald_peers::discovery::{API, NODEINFO};
use herald_peers::keys::WELL_KNOWN;
use herald_ports::{Keyring, Store};
use herald_records::STORE;
use lunarlight_activitypub::nodeinfo::WELL_KNOWN as NODEINFO_LINKS;
use lunarlight_activitypub::webfinger::WELL_KNOWN as WEBFINGER;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_http::{Http, percent};
use lunarlight_rand::Random;

use super::actors::{actor, counted, documented, domain, fingered, inboxed, noted, outboxed};
use super::apps::{posted, standing};
use super::discovery::{discovered, nodeinfo, nodeinfo_links};
use super::feeds::{api, signed};
use super::front::{archived, asked, pictured, rooted};
use super::handing::handed;
use super::replies::{Answered, Reply, gone, missing, refusal, text_reply, unmethodical};
use super::webhooks::{app_hooked, hooked};
use super::{Inbound, Serving};
use crate::acting::{Found, Standing};
use crate::command_endpoints::{INTERACTIONS, MATRIX, commanded};
use crate::pressing::HAND_OVER;

/// Where the server answers whether it is up.
pub const HEALTH: &str = "/healthz";
/// What the server answers at [`HEALTH`].
const UP: &str = "herald is up";
/// Where a forge delivers its webhooks, before the source's name.
pub(crate) const HOOKS: &str = "/hooks/";
/// Where a GitHub App delivers its webhooks, before the App's name.
pub(crate) const APP_HOOKS: &str = "/hooks/app/";
/// Where apps post their projects' events: `/api/projects/<project>/events`.
pub const PROJECTS: &str = "/api/projects/";
/// The root of herald's base, as [`under`] names it.
const ROOT: &str = "/";
/// The inbox every actor herald serves shares.
const SHARED_INBOX: &str = "/inbox";
/// Where herald's actors are served, before an actor's name.
const USERS: &str = "/users/";

/// The reply to `method` on `target` that needs no composed herald, where
/// there is one: whether it is up, at [`HEALTH`] under `base`, and
/// herald's mark and crab. A host that composes herald per request answers
/// it once its config loads, before it opens a store.
#[must_use]
pub fn uncomposed(method: &str, target: &str, base: &str) -> Option<Reply> {
    let path = target.split_once('?').map_or(target, |(path, _)| path);
    fixed(method, under(base, path)?).map(|answered| answered.reply)
}

/// The reply to `method` on `path` that is the same on every host and for
/// every config: whether it is up, and herald's mark and crab.
fn fixed(method: &str, path: &str) -> Option<Answered> {
    match (method, path) {
        ("GET", HEALTH) => Some(text_reply(status::OK, UP)),
        ("GET", MARK) => Some(pictured(MARK_PNG)),
        ("GET", CRAB) => Some(pictured(CRAB_PNG)),
        _ => None,
    }
}

/// `path` as herald routes it, where it lies under `base`, the path every
/// endpoint is served under: `base` taken off, and the root where nothing
/// is left.
#[must_use]
pub fn under<'a>(base: &str, path: &'a str) -> Option<&'a str> {
    let rest = path.strip_prefix(base)?;
    match rest {
        "" => Some("/"),
        rest if rest.starts_with('/') => Some(rest),
        _ => None,
    }
}

/// The reply to `inbound`, and the work it leaves: health, forge webhooks,
/// herald's ActivityPub actors, their Notes, inboxes and WebFinger
/// (ADR-0002), the store a Worker keeps where this run serves it
/// (ADR-0119), and `/`, each feed's archive and herald's mark (ADR-0141).
/// Every webhook and activity is verified and admitted before it is parsed
/// (ADR-0007, ADR-0013), and its work is left for after the reply.
pub async fn answer<
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    let Some(path) = under(&serving.config.server.base, inbound.path) else {
        return missing("such path");
    };
    if let Some(answered) = super::status_page::served(serving, path, inbound).await {
        return answered;
    }
    if let Some(served) = serving.served.filter(|_| path == STORE) {
        return super::store::kept(serving, served, inbound).await;
    }
    if let Some(answered) = fixed(inbound.method, path) {
        return answered;
    }
    if let Some(archive) = asked(path) {
        return archived(serving, inbound, archive).await;
    }
    match (inbound.method, path) {
        (_, ROOT) => rooted(serving, inbound).await,
        ("GET", WEBFINGER) => fingered(serving, inbound).await,
        ("GET", WELL_KNOWN) => signed(serving, inbound, discovered(serving, inbound).await).await,
        ("GET", NODEINFO_LINKS) => nodeinfo_links(serving, inbound),
        ("GET", NODEINFO) => nodeinfo(serving, inbound),
        ("POST", SHARED_INBOX) => match domain(serving.connected, inbound.host()) {
            Some(audience) => inboxed(serving, inbound, audience).await,
            None => missing("actor on this host"),
        },
        (_, SHARED_INBOX) => unmethodical(allowed::POST),
        (_, HEALTH | MARK | CRAB | WEBFINGER | WELL_KNOWN | NODEINFO_LINKS | NODEINFO) => {
            unmethodical(allowed::GET)
        }
        (method, path) => prefixed(serving, method, path, inbound).await,
    }
}

/// The reply to `method` on `path`, a path under one of the prefixes the
/// server routes by: the HTTP API, command endpoints, webhooks and actors.
async fn prefixed<
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    method: &str,
    path: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    if let Some(rest) = path
        .strip_prefix(API)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
    {
        return api(serving, inbound, rest).await;
    }
    if let Some(rest) = path.strip_prefix(PROJECTS) {
        return projects(serving, method, rest, inbound).await;
    }
    if let Some(destination) = path.strip_prefix(INTERACTIONS) {
        return if method == "POST" {
            commanded(serving, Endpoint::Posted, destination, "", inbound).await
        } else {
            unmethodical(allowed::POST)
        };
    }
    if let Some((destination, rest)) = path
        .strip_prefix(MATRIX)
        .and_then(|rest| rest.split_once('/'))
    {
        return commanded(serving, Endpoint::Pushed, destination, rest, inbound).await;
    }
    if let Some(app) = path.strip_prefix(APP_HOOKS) {
        return if method == "POST" {
            app_hooked(serving, app, inbound).await
        } else {
            unmethodical(allowed::POST)
        };
    }
    if let Some(source) = path.strip_prefix(HOOKS) {
        return if method == "POST" {
            hooked(serving, source, inbound).await
        } else {
            unmethodical(allowed::POST)
        };
    }
    if let Some(rest) = path.strip_prefix(HAND_OVER) {
        return handed(serving, method, rest, inbound).await;
    }
    match path.strip_prefix(USERS) {
        Some(rest) => users(serving, method, rest, inbound).await,
        None => missing("such path"),
    }
}

/// The reply to `method` on `rest`, the path after [`PROJECTS`]: an app's
/// event posted, or where one stands.
async fn projects<S: Store, C: Clock, G, V: Verifier, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    method: &str,
    rest: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    let Some(segments) = rest
        .split('/')
        .map(|segment| percent::decode_text(segment).ok())
        .collect::<Option<Vec<_>>>()
    else {
        return missing("such path");
    };
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    match (method, segments.as_slice()) {
        ("POST", [project, "events"]) => posted(serving, project, inbound).await,
        ("GET", [project, "events", id]) => standing(serving, project, id, inbound).await,
        (_, [_, "events"]) => unmethodical(allowed::POST),
        (_, [_, "events", _]) => unmethodical(allowed::GET),
        _ => missing("such path"),
    }
}

/// The reply to `method` on `rest`, the path after [`USERS`]: an actor's
/// document, inbox, Notes, outbox or followers.
async fn users<S: Store, C: Clock, G: Signer, V: Verifier, H, P: Http, K: Keyring>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    method: &str,
    rest: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    let parts: Vec<&str> = rest.split('/').collect();
    let name = parts.first().copied().unwrap_or_default();
    let acting = match actor(serving, name, inbound.host()).await {
        Ok(Found::Acting(acting)) if acting.standing == Standing::Gone => return gone(),
        Ok(Found::Acting(acting)) => acting,
        Ok(Found::Ambiguous(why)) => return text_reply(status::NOT_FOUND, &why),
        Ok(Found::Missing) => return missing("such actor"),
        Err(error) => return refusal(status::UNAVAILABLE, error.to_string()),
    };
    let served = acting.actor();
    match (method, parts.as_slice()) {
        ("GET", [_]) => documented(serving, served).await,
        ("POST", [_, "inbox"]) => inboxed(serving, inbound, served.domain()).await,
        ("GET", [_, "notes", key]) => noted(serving, served, key).await,
        ("GET", [_, "outbox"]) => outboxed(serving, served, inbound.query).await,
        ("GET", [_, "followers"]) => counted(serving, served, acting.destination()).await,
        (_, [_, "inbox"]) => unmethodical(allowed::POST),
        (_, [_] | [_, "outbox" | "followers"] | [_, "notes", _]) => unmethodical(allowed::GET),
        _ => missing("such path"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whether_it_is_up_is_answered_uncomposed() {
        let up = uncomposed("GET", "/healthz", "").unwrap();
        assert_eq!((up.status, up.body.as_slice()), (200, UP.as_bytes()));
        assert_eq!(uncomposed("GET", "/healthz?probe=1", ""), Some(up.clone()));
        assert_eq!(uncomposed("POST", "/healthz", ""), None);
        assert_eq!(uncomposed("GET", "/healthz/more", ""), None);
        assert_eq!(uncomposed("GET", "/inbox", ""), None);
        assert_eq!(uncomposed("GET", "/herald/healthz", "/herald"), Some(up));
        assert_eq!(uncomposed("GET", "/healthz", "/herald"), None);
        assert_eq!(uncomposed("GET", "/heraldhealthz", "/herald"), None);
        let mark = uncomposed("GET", "/herald/mark.png?v=1", "/herald").unwrap();
        assert_eq!(
            (mark.status, mark.kind, mark.body.as_slice()),
            (200, "image/png", herald_pages::MARK_PNG)
        );
        assert_eq!(uncomposed("POST", "/mark.png", ""), None);
        let crab = uncomposed("GET", "/crab.png", "").unwrap();
        assert_eq!(
            (crab.kind, crab.body.as_slice()),
            ("image/png", herald_pages::CRAB_PNG)
        );
        assert_eq!(uncomposed("GET", "/", ""), None);
    }

    #[test]
    fn a_path_is_routed_where_it_lies_under_the_base() {
        assert_eq!(under("", "/hooks/gate"), Some("/hooks/gate"));
        assert_eq!(under("/herald", "/herald/hooks/gate"), Some("/hooks/gate"));
        assert_eq!(under("/herald", "/herald"), Some("/"));
        assert_eq!(under("/herald", "/heraldry/hooks"), None);
        assert_eq!(under("/herald", "/hooks/gate"), None);
    }
}
