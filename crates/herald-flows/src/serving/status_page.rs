//! The operator's status page, its JSON and its stylesheet, served where
//! `[status] serve` says: the page to the viewer its access names, the JSON
//! to a token scoped to `status:read`, each checked before the activity
//! record is read, and every reply uncached, unframed and unreferred
//! (ADR-0099).

use herald_config::StatusAccess;
use herald_core::{allowed, digest, media, same, status};
use herald_pages::{CSS, HEADERS, JSON, PAGE, Page, STYLE, STYLESHEET, proxied};
use herald_ports::{Activity as _, Clock, Store};

use super::replies::{Answered, headed, refusal, replied, unmethodical};
use super::{Inbound, Serving};

/// What a page or its JSON is refused with where the page is served with an
/// access herald does not serve.
const UNSERVED: &str = "herald serves the status page with access = \"proxy\" alone";

/// What the page's stylesheet is linked as, beside the page.
const LINKED: &str = "status.css";

/// The reply to `inbound` at `path`, where it is one of the page's and the
/// config serves the page.
pub(super) async fn served<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    path: &str,
    inbound: &Inbound<'_>,
) -> Option<Answered> {
    if !serving.config.status.serve || ![PAGE, JSON, STYLESHEET].contains(&path) {
        return None;
    }
    let answered = match (inbound.method, path) {
        ("GET", STYLESHEET) => replied(status::OK, CSS, STYLE),
        ("GET", JSON) => match presented(serving, inbound) {
            Ok(()) => read(serving, (media::JSON, Page::json)).await,
            Err(refused) => refused,
        },
        ("GET", _) => match viewed(serving, inbound) {
            Ok(()) => read(serving, (media::HTML, |page: &Page| page.html(LINKED))).await,
            Err(refused) => refused,
        },
        _ => unmethodical(allowed::GET),
    };
    Some(headed(answered, &HEADERS))
}

/// Whether `inbound` presents a token the config scopes to `status:read`.
fn presented<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Result<(), Answered> {
    let token = inbound
        .header("authorization")
        .and_then(herald_core::bearer);
    let known = token.is_some_and(|token| {
        let sought = digest(token);
        serving
            .config
            .status
            .tokens
            .iter()
            .fold(false, |known, held| {
                same(held.as_bytes(), sought.as_bytes()) || known
            })
    });
    if known {
        return Ok(());
    }
    let mut refused = refusal(
        status::UNAUTHORIZED,
        "the status page's JSON was asked for with no token scoped to status:read",
    );
    refused
        .reply
        .headers
        .push(("www-authenticate".to_owned(), "Bearer".to_owned()));
    Err(refused)
}

/// Whether `inbound` comes from a viewer the page's access names.
fn viewed<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Result<(), Answered> {
    let StatusAccess::Proxy(proxy) = &serving.config.status.access else {
        return Err(refusal(status::FORBIDDEN, UNSERVED));
    };
    proxied(inbound.peer, &proxy.from, inbound.header(&proxy.header))
        .map(drop)
        .map_err(|unproxied| refusal(status::FORBIDDEN, unproxied.why()))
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
