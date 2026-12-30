//! The operator's status page, its JSON and its stylesheet, served where
//! `[status] serve` says: the page to the viewer its access names, the JSON
//! to a token scoped to `status:read`, each checked before the activity
//! record is read, and every reply uncached, unframed and unreferred
//! (ADR-0099).

use std::collections::BTreeSet;

use herald_config::StatusAccess;
use herald_core::{ActivityDay, digest, media, status};
use herald_pages::{CSS, HEADERS, LINKED, Link, Page, SIGN_IN_HEADERS, STYLE, Viewed, proxied};
use herald_ports::{Activity as _, LinkKeys as _, Store};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Verifier};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::same;

use super::replies::{Answered, headed, missing, refusal, replied};
use super::status_sign_in::{forged, offered, signing, viewer};
use super::{Inbound, Route, Serving};
use crate::status_link::{opens, unread};

/// What a page is refused with where its address carries no link.
const UNLINKED: &str =
    "the status page was asked for with no link; herald status --link prints one";

/// What a page is refused with where its link is not good.
const UNOPENED: &str = "the status page's link has ended, or is not signed under the key the store keeps; herald status --link prints a new one";

/// What a page is refused with where the store keeps no key.
const KEYLESS: &str =
    "the status page was asked for by link where the store keeps no key for links";

/// The headers every reply of the page carries, as its access has them.
fn guarded<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    answered: Answered,
) -> Answered {
    let headers = match serving.config.status.access {
        StatusAccess::SignIn(_) => &SIGN_IN_HEADERS,
        StatusAccess::Link | StatusAccess::Proxy(_) => &HEADERS,
    };
    headed(answered, headers)
}

/// The page, to the viewer its access names.
pub(super) async fn paged<S: Store, C: Clock, G: Sealer, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    let answered = match viewing(serving, inbound).await {
        Ok(None) => {
            let shown = |days: &[ActivityDay], at, most| Page::of(days, at, most).html(LINKED);
            read(serving, (media::HTML, shown)).await
        }
        Ok(Some((viewed, forged))) => {
            let shown = |days: &[ActivityDay], at, most| {
                Page::viewed(days, (at, most), (&viewed, &forged)).html(LINKED)
            };
            read(serving, (media::HTML, shown)).await
        }
        Err(refused) => *refused,
    };
    guarded(serving, answered)
}

/// The page's JSON, to a token scoped to `status:read`.
pub(super) async fn told<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    let answered = if presented(serving, inbound) {
        let shown = |days: &[ActivityDay], at, most| Page::of(days, at, most).json();
        read(serving, (media::JSON, shown)).await
    } else {
        unpresented()
    };
    guarded(serving, answered)
}

/// The page's stylesheet.
pub(super) fn styled<S, C, G, V, H, P, K>(serving: &Serving<'_, S, C, G, V, H, P, K>) -> Answered {
    guarded(serving, replied(status::OK, CSS, STYLE))
}

/// The reply to `inbound`, which came by `route`, one of the sign-in's.
pub(super) async fn signing_in<
    S: Store,
    C: Clock,
    G: Sealer + Random,
    V: Verifier,
    H: Http,
    P,
    K,
>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    route: Route,
    inbound: &Inbound<'_>,
) -> Answered {
    let answered = match &serving.config.status.access {
        StatusAccess::SignIn(sign_in) => signing(serving, sign_in, route, inbound).await,
        StatusAccess::Link | StatusAccess::Proxy(_) => missing("such page"),
    };
    guarded(serving, answered)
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

/// Whose rows `inbound` is shown: every row where it comes from a viewer a
/// link or a proxy names, a signed-in viewer's where the page is read by
/// sign-in, with the sources that read their forge themselves.
///
/// # Errors
///
/// Its refusal, or the page offering to sign in where no viewer is signed
/// in.
async fn viewing<S: Store, C: Clock, G: Sealer, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Result<Option<(Viewed, BTreeSet<String>)>, Box<Answered>> {
    let forbidden = |why: &str| Err(Box::new(refusal(status::FORBIDDEN, why)));
    match &serving.config.status.access {
        StatusAccess::Proxy(proxy) => {
            match proxied(inbound.peer, &proxy.from, inbound.header(&proxy.header)) {
                Ok(_) => Ok(None),
                Err(unproxied) => forbidden(unproxied.why()),
            }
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
                Err(error) => return Err(Box::new(refusal(status::UNAVAILABLE, unread(&error)))),
            };
            let now = serving.ports.clock.now();
            match kept {
                Some(key) if opens(serving.verifier, &key.value, &link, now).await => Ok(None),
                Some(_) => forbidden(UNOPENED),
                None => forbidden(KEYLESS),
            }
        }
        StatusAccess::SignIn(sign_in) => match viewer(serving, sign_in, inbound).await? {
            Some(viewed) => {
                let forged = forged(serving, sign_in, &viewed.host);
                Ok(Some((viewed, forged)))
            }
            None => Err(Box::new(offered(serving, sign_in))),
        },
    }
}

/// The page of the activity record the store keeps, as `shown` writes it
/// from its days, the time and how many entries it shows, answered as the
/// media type `kind`.
async fn read<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (kind, shown): (
        &'static str,
        impl FnOnce(&[ActivityDay], Timestamp, usize) -> String,
    ),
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
            let body = shown(&days, serving.ports.clock.now(), most);
            replied(status::OK, kind, body)
        }
        Err(error) => refusal(
            status::UNAVAILABLE,
            format!("the activity record could not be read: {error}"),
        ),
    }
}
