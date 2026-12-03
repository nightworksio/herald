//! The operator's status page, its JSON and its stylesheet, served where
//! `[status] serve` says: the page to the viewer its access names, the JSON
//! to a token scoped to `status:read`, each checked before the activity
//! record is read, and every reply uncached, unframed and unreferred
//! (ADR-0099).

use herald_config::StatusAccess;
use herald_core::{allowed, digest, media, same, status};
use herald_pages::{CSS, HEADERS, JSON, LINKED, Link, PAGE, Page, STYLE, STYLESHEET, proxied};
use herald_ports::{Activity as _, Clock, LinkKeys as _, Store, Verifier};

use super::replies::{Answered, headed, refusal, replied, unmethodical};
use super::{Inbound, Serving};
use crate::status_link::{opens, unread};

/// What a page is refused with where the page is served with an access
/// herald does not serve.
const UNSERVED: &str = "herald serves the status page with access = \"link\" or \"proxy\"";

/// What a page is refused with where its address carries no link.
const UNLINKED: &str =
    "the status page was asked for with no link; herald status --link prints one";

/// What a page is refused with where its link is not good.
const UNOPENED: &str = "the status page's link has ended, or is not signed under the key the store keeps; herald status --link prints a new one";

/// What a page is refused with where the store keeps no key.
const KEYLESS: &str =
    "the status page was asked for by link where the store keeps no key for links";

/// The reply to `inbound` at `path`, where it is one of the page's and the
/// config serves the page.
pub(super) async fn served<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    path: &str,
    inbound: &Inbound<'_>,
) -> Option<Answered> {
    if !serving.config.status.serve || ![PAGE, JSON, STYLESHEET].contains(&path) {
        return None;
    }
    let answered = match (inbound.method, path) {
        ("GET", STYLESHEET) => replied(status::OK, CSS, STYLE),
        ("GET", JSON) if presented(serving, inbound) => {
            read(serving, (media::JSON, Page::json)).await
        }
        ("GET", JSON) => unpresented(),
        ("GET", _) => match unviewed(serving, inbound).await {
            None => read(serving, (media::HTML, |page: &Page| page.html(LINKED))).await,
            Some(refused) => refused,
        },
        _ => unmethodical(allowed::GET),
    };
    Some(headed(answered, &HEADERS))
}

/// Whether `inbound` presents a token the config scopes to `status:read`,
/// each token held compared whatever the others are.
fn presented<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> bool {
    let token = inbound
        .header("authorization")
        .and_then(herald_core::bearer);
    token.is_some_and(|token| {
        let sought = digest(token);
        let tokens = &serving.config.status.tokens;
        let known = tokens
            .iter()
            .filter(|held| same(held.as_bytes(), sought.as_bytes()));
        known.count() > 0
    })
}

/// The refusal of the JSON asked for with no token scoped to `status:read`.
fn unpresented() -> Answered {
    let mut refused = refusal(
        status::UNAUTHORIZED,
        "the status page's JSON was asked for with no token scoped to status:read",
    );
    refused
        .reply
        .headers
        .push(("www-authenticate".to_owned(), "Bearer".to_owned()));
    refused
}

/// The refusal of `inbound` where it comes from no viewer the page's
/// access names.
async fn unviewed<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Option<Answered> {
    let forbidden = |why: &str| Some(refusal(status::FORBIDDEN, why));
    match &serving.config.status.access {
        StatusAccess::Proxy(proxy) => {
            proxied(inbound.peer, &proxy.from, inbound.header(&proxy.header))
                .err()
                .and_then(|unproxied| forbidden(unproxied.why()))
        }
        StatusAccess::Link => {
            let Some(link) = inbound.query.and_then(Link::parse) else {
                return forbidden(UNLINKED);
            };
            let Some(keys) = serving.ports.store.link_keys() else {
                return forbidden(KEYLESS);
            };
            let kept = match keys.link_key().await {
                Ok(kept) => kept,
                Err(error) => return Some(refusal(status::UNAVAILABLE, unread(&error))),
            };
            let now = serving.ports.clock.now();
            match kept {
                Some(key) if opens(serving.verifier, &key.value, &link, now).await => None,
                Some(_) => forbidden(UNOPENED),
                None => forbidden(KEYLESS),
            }
        }
        StatusAccess::SignIn => forbidden(UNSERVED),
    }
}

/// The page of the activity record the store keeps, as `shown` writes it,
/// answered as the media type `kind`.
async fn read<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (kind, shown): (&'static str, impl FnOnce(&Page) -> String),
) -> Answered {
    let Some(activity) = serving
        .ports
        .store
        .activity()
        .filter(|_| serving.config.retention.activity.is_some())
    else {
        return refusal(
            status::NOT_FOUND,
            "the status page was asked for where herald keeps no activity record",
        );
    };
    match activity.activity_days().await {
        Ok(days) => {
            let most = serving.config.status.most.get();
            let page = Page::of(&days, serving.ports.clock.now(), most);
            replied(status::OK, kind, shown(&page))
        }
        Err(error) => refusal(
            status::UNAVAILABLE,
            format!("the activity record could not be read: {error}"),
        ),
    }
}
