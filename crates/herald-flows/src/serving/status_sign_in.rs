//! The status page read by the forge's sign-in: a viewer signed in by the
//! forge's device flow or its web redirect, through the one forge source
//! the config names, a pending sign-in kept in a short-lived cookie sealed
//! under a key derived from the link key and nothing of it in the store,
//! the repositories they administer read once with their own token, and
//! those kept in a cookie signed under the link key (ADR-0099 decision 6).

use std::collections::BTreeSet;
use std::sync::Arc;

use herald_config::StatusSignIn;
use herald_core::{allowed, challenge, form_field, media, status};
use herald_kinds::Unpolled;
use herald_kinds::{Authorizing, Device, Exchanging, Polled, Viewer, Viewing};
use herald_pages::{
    DEVICE, DONE, Held, Linked, PENDING_PURPOSE, Pending, REDIRECT, SIGNED_IN, Viewed, carried,
    ended, named,
};
use herald_ports::{
    Activity as _, Base, LinkKeys as _, OperatorToken, Store, opened_with, sealed_with, signature,
    verified,
};
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, Sealer, Sealing, Signer, Verifier, encode_hex};
use lunarlight_http::Http;
use lunarlight_rand::Random;
use lunarlight_secret::{DynSecrets, Secret, same};

use super::replies::{Answered, LOCATION, missing, refusal, replied, unmethodical};
use super::{Inbound, Serving};
use crate::budget::Budgeted;
use crate::status_link::{NAME, kept_key, unread};

/// The paths the sign-in is served at, under the server's base.
pub(super) const PATHS: [&str; 4] = [DEVICE, DONE, REDIRECT, SIGNED_IN];

/// How many random bytes a key, a state, a verifier or a form's token is
/// drawn from.
const RANDOM: usize = 32;

/// The longest a device code is kept, whatever the forge says it lasts.
const DEVICE_MOST: SignedDuration = SignedDuration::from_mins(15);

/// How long a viewer sent to the forge's authorize page has to come back:
/// as long as GitHub's code lasts.
const REDIRECT_LASTS: SignedDuration = SignedDuration::from_mins(10);

/// What a sign-in is refused with where the store keeps no records.
const KEYLESS: &str = "the status page's sign-in was asked for where the store keeps no key to sign a viewer in under";

/// What a sign-in is refused with where the host reads no secrets for it.
const UNREACHED: &str = "this host signs no viewer in at the forge";

/// What a sign-in is refused with where the request is not the page's own.
const CROSS_SITE: &str = "the status page's sign-in was posted from another site, or named none";

/// What a sign-in is refused with where no pending sign-in of its flow is
/// carried, or it ended.
const UNPENDING: &str = "the status page's sign-in was asked after with no pending sign-in, or one that ended or is not sealed under the kept key";

/// What a Done press is refused with where its form's token is not the
/// pending sign-in's.
const UNTOKENED: &str =
    "the status page's Done form carried no token, or not the pending sign-in's";

/// What a redirect back is refused with where its state is not the pending
/// sign-in's.
const UNSTATED: &str = "the forge sent the viewer back with no state, or not the pending sign-in's";

/// What a redirect back is refused with where it carries no code.
const UNCODED: &str = "the forge sent the viewer back with no code";

/// What a sign-in is refused with where its pending sign-in's `Set-Cookie`
/// is longer than [`lunarlight_http::cookie::MOST_BYTES`], which a browser
/// does not keep.
const LONG_PENDING: &str = "the pending sign-in's cookie is longer than a browser keeps";

/// What a sign-in is refused with where it names no source the config
/// connects.
const UNSOURCED: &str = "the status page's sign-in names no forge source of this config";

/// What a redirect back is refused with where no client secret is named.
const UNSECRETED: &str = "the status page's sign-in names no client secret";

/// What a redirect is refused with where the config gives no public
/// address.
const UNADDRESSED: &str =
    "the redirect sends the viewer back under [server] url, which the config does not give";

/// What a sign-in is refused with where the system's random generator made
/// nothing.
const RANDOMLESS: &str = "the system's random generator failed, so no sign-in was begun";

/// What a sign-in is refused with where the cookie would hold more than a
/// browser keeps.
const OVERFULL: &str =
    "the viewer administers more repositories the record names than one cookie holds";

/// What the forge's sign-in reaches: what signs the viewer in, a
/// connection to its web root, and one to the source's API.
struct Reached<'s, H> {
    viewer: Arc<dyn Viewer>,
    web: H,
    api: H,
    secrets: &'s dyn DynSecrets,
}

/// The reply to `inbound` at `path`, one of [`PATHS`], where the page is
/// read by `sign_in`.
pub(super) async fn signing<S: Store, C: Clock, G: Signer + Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    path: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    match (inbound.method, path) {
        ("POST", DEVICE) if sign_in.device => device(serving, sign_in, inbound).await,
        ("POST", DONE) if sign_in.device => done(serving, sign_in, inbound).await,
        ("GET", REDIRECT) if sign_in.redirect => redirect(serving, sign_in).await,
        ("GET", SIGNED_IN) if sign_in.redirect => called_back(serving, sign_in, inbound).await,
        (_, DEVICE | DONE) if sign_in.device => unmethodical(allowed::POST),
        (_, REDIRECT | SIGNED_IN) if sign_in.redirect => unmethodical(allowed::GET),
        _ => missing("such page"),
    }
}

/// The viewer `inbound`'s cookie holds, where it holds one signed under the
/// kept key, through `sign_in`'s source, and still signed in.
///
/// # Errors
///
/// The key could not be read.
pub(super) async fn viewer<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Option<Viewed>, Box<Answered>> {
    let Some(Held::Viewed { held, signature }) =
        carried(inbound.headers).and_then(|value| Held::parse(value.expose()))
    else {
        return Ok(None);
    };
    let Some(keys) = serving.ports.store.link_keys() else {
        return Ok(None);
    };
    let kept = keys
        .link_key()
        .await
        .map_err(|error| unavailable(unread(&error)))?;
    let Some(key) = kept else {
        return Ok(None);
    };
    let signed = verified(
        serving.verifier,
        Algorithm::HmacSha256,
        key.value.key.as_bytes(),
        &Viewed::signed(&held),
        &signature,
    )
    .await;
    let now = serving.ports.clock.now();
    Ok(signed
        .then(|| Viewed::read(&held))
        .flatten()
        .filter(|viewed| {
            viewed.source == sign_in.source.as_str() && viewed.fresh(now, sign_in.signed_in_for)
        }))
}

/// The page offering the ways to sign in `sign_in` names.
pub(super) fn offered<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
) -> Answered {
    let html = linked(serving).sign_in((sign_in.device, sign_in.redirect));
    replied(status::OK, media::HTML, html)
}

/// What the sign-in's pages link under the server's base.
fn linked<'s, S, C, G, V, H, P, K>(serving: &'s Serving<'_, S, C, G, V, H, P, K>) -> Linked<'s> {
    Linked {
        base: &serving.config.server.base,
    }
}

/// A device code asked for the viewer and shown with a Done form, the code
/// kept sealed in the cookie.
async fn device<S: Store, C: Clock, G: Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Answered {
    if !same_site(inbound) {
        return *forbidden(CROSS_SITE);
    }
    let begun = async {
        let reached = reached(serving, sign_in)?;
        let web = Budgeted::new(&reached.web, serving.ports.budget, serving.ports.clock);
        let device = reached.viewer.device(&web).await.map_err(unpolled)?;
        let token = drawn(serving)?;
        let lasts = device.expires.min(DEVICE_MOST);
        let html = linked(serving).device((&device.user_code, &device.verification), &token, false);
        let pending = Pending::Device {
            device_code: device.device_code.expose().to_owned(),
            user_code: device.user_code,
            verification: device.verification,
            token,
            until: until(serving.ports.clock.now(), lasts),
        };
        let cookie = sealed(serving, sign_in, &pending, lasts).await?;
        Ok(cookied(
            replied(status::OK, media::HTML, html),
            Some(cookie),
        ))
    };
    begun.await.unwrap_or_else(unboxed)
}

/// The device code the cookie keeps asked after once: the viewer signed in
/// where they finished, shown the code again where they have not.
async fn done<S: Store, C: Clock, G: Signer + Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Answered {
    if !same_site(inbound) {
        return *forbidden(CROSS_SITE);
    }
    let finished = async {
        let Pending::Device {
            device_code,
            user_code,
            verification,
            token,
            until,
        } = pending(serving, sign_in, inbound).await?
        else {
            return Err(forbidden(UNPENDING));
        };
        let posted = form_field(inbound.body, "token").unwrap_or_default();
        if !same(token.as_bytes(), posted.as_bytes()) {
            return Err(forbidden(UNTOKENED));
        }
        let reached = reached(serving, sign_in)?;
        let web = Budgeted::new(&reached.web, serving.ports.budget, serving.ports.clock);
        let asked = Device {
            user_code,
            verification,
            device_code: Secret::named("the device code", device_code),
            interval: SignedDuration::ZERO,
            expires: until.duration_since(serving.ports.clock.now()),
        };
        match reached
            .viewer
            .polled(&web, &asked)
            .await
            .map_err(unpolled)?
        {
            Polled::Pending | Polled::Slower => {
                let shown = (asked.user_code.as_str(), asked.verification.as_str());
                let html = linked(serving).device(shown, &token, true);
                Ok(replied(status::OK, media::HTML, html))
            }
            Polled::Ended(why) => Err(Box::new(cookied(*forbidden(why), ended()))),
            Polled::Signed(token) => signed(serving, sign_in, &reached, &token).await,
        }
    };
    finished.await.unwrap_or_else(unboxed)
}

/// The viewer sent to the forge's authorize page with a state and a PKCE
/// challenge, the state and the verifier kept sealed in the cookie.
async fn redirect<S: Store, C: Clock, G: Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
) -> Answered {
    let sent = async {
        let reached = reached(serving, sign_in)?;
        let state = drawn(serving)?;
        let verifier = drawn(serving)?;
        let callback = callback(serving)?;
        let authorize = reached
            .viewer
            .authorize(Authorizing {
                callback: &callback,
                state: &state,
                challenge: &challenge(&verifier),
            })
            .map_err(unpolled)?;
        let pending = Pending::Redirect {
            state,
            verifier,
            until: until(serving.ports.clock.now(), REDIRECT_LASTS),
        };
        let cookie = sealed(serving, sign_in, &pending, REDIRECT_LASTS).await?;
        let mut answered = replied(status::SEE_OTHER, media::TEXT, "");
        answered
            .reply
            .headers
            .push((LOCATION.to_owned(), authorize));
        Ok(cookied(answered, Some(cookie)))
    };
    sent.await.unwrap_or_else(unboxed)
}

/// The viewer the forge sent back with a code and the pending sign-in's
/// state signed in, the code exchanged with the client secret and the
/// verifier.
async fn called_back<S: Store, C: Clock, G: Signer + Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Answered {
    let back = async {
        let Pending::Redirect {
            state, verifier, ..
        } = pending(serving, sign_in, inbound).await?
        else {
            return Err(forbidden(UNPENDING));
        };
        let query = inbound.query.unwrap_or_default().as_bytes();
        let carried = form_field(query, "state").unwrap_or_default();
        if !same(state.as_bytes(), carried.as_bytes()) {
            return Err(forbidden(UNSTATED));
        }
        let code = form_field(query, "code")
            .ok_or(UNCODED)
            .map_err(forbidden)?;
        let reached = reached(serving, sign_in)?;
        let secret = client_secret(&reached, sign_in).await?;
        let callback = callback(serving)?;
        let web = Budgeted::new(&reached.web, serving.ports.budget, serving.ports.clock);
        let exchanging = Exchanging {
            code: &code,
            callback: &callback,
            verifier: &verifier,
            secret: &secret,
        };
        let token = reached
            .viewer
            .exchanged(&web, exchanging)
            .await
            .map_err(unpolled)?;
        signed(serving, sign_in, &reached, &token).await
    };
    back.await.unwrap_or_else(unboxed)
}

/// The viewer holding `token` signed in: the repositories they administer
/// among those the record names read once with it, and kept in a cookie
/// signed under the link key for as long as `sign_in` says.
async fn signed<S: Store, C: Clock, G: Signer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    reached: &Reached<'_, H>,
    token: &OperatorToken,
) -> Result<Answered, Box<Answered>> {
    let host = reached.viewer.host();
    let repositories = administered(serving, (sign_in, reached, &host), token).await?;
    let viewed = Viewed {
        source: sign_in.source.as_str().to_owned(),
        host,
        until: until(serving.ports.clock.now(), sign_in.signed_in_for),
        repositories,
    };
    let key = key(serving).await?;
    let held = viewed.held();
    let signature = signature(
        serving.ports.signer,
        Algorithm::HmacSha256,
        &key,
        &Viewed::signed(&held),
    )
    .await
    .map_err(|error| unavailable(format!("the viewer's cookie could not be signed: {error}")))?;
    let Some(cookie) = Held::Viewed { held, signature }.fitted(sign_in.signed_in_for, true) else {
        return Err(Box::new(cookied(*forbidden(OVERFULL), ended())));
    };
    let html = linked(serving).signed_in();
    Ok(cookied(
        replied(status::OK, media::HTML, html),
        Some(cookie),
    ))
}

/// The repositories on `host` the record's entries name, as [`named`]
/// reads them, that the viewer holding `token` administers, each read
/// with it through the source's API.
///
/// # Errors
///
/// The record could not be read, or a repository could not be read for
/// any reason but the forge finding no such repository for the viewer:
/// nobody is signed in.
async fn administered<S: Store, C: Clock, G, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (sign_in, reached, host): (&StatusSignIn, &Reached<'_, H>, &str),
    token: &OperatorToken,
) -> Result<BTreeSet<String>, Box<Answered>> {
    let days = match serving.ports.store.activity() {
        Some(activity) => activity.activity_days().await.map_err(|error| {
            unavailable(format!("the activity record could not be read: {error}"))
        })?,
        None => Vec::new(),
    };
    let forged = forged(serving, sign_in, host);
    let repositories: BTreeSet<&str> = days
        .iter()
        .flat_map(|day| &day.entries)
        .filter_map(|happened| named(happened, &forged))
        .filter(|(on, _)| *on == host)
        .map(|(_, repository)| repository)
        .collect();
    let api = Budgeted::new(&reached.api, serving.ports.budget, serving.ports.clock);
    let mut administered = BTreeSet::new();
    for repository in repositories {
        let administers = reached
            .viewer
            .administers(&api, token, repository)
            .await
            .map_err(unpolled)?;
        if administers {
            administered.insert(repository.to_owned());
        }
    }
    Ok(administered)
}

/// The sources of the config that read the forge on `host` themselves, by
/// name: each GitHub or GitLab source that `sign_in`'s client would sign a
/// viewer in through at that forge.
pub(super) fn forged<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    host: &str,
) -> BTreeSet<String> {
    let viewing = viewing(sign_in);
    serving
        .config
        .sources
        .iter()
        .filter(|(_, source)| {
            source
                .viewer(&viewing)
                .is_ok_and(|viewer| viewer.host() == host)
        })
        .map(|(name, _)| name.as_str().to_owned())
        .collect()
}

/// The sign-in client `sign_in` names.
fn viewing(sign_in: &StatusSignIn) -> Viewing<'_> {
    Viewing {
        client_id: &sign_in.client_id,
        web: sign_in.web.as_deref(),
    }
}

/// What signs a viewer in through `sign_in`'s source, and the connections
/// it reaches.
fn reached<'s, S, C, G, V, H, P, K>(
    serving: &'s Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
) -> Result<Reached<'s, H>, Box<Answered>> {
    let pressing = serving.pressing.ok_or(UNREACHED).map_err(forbidden)?;
    let source = serving
        .config
        .sources
        .get(&sign_in.source)
        .ok_or(UNSOURCED)
        .map_err(unavailable)?;
    let viewer = source.viewer(&viewing(sign_in)).map_err(unavailable)?;
    let signing = viewer.signing().map_err(unavailable)?;
    let web = (pressing.connect)(Base::At(&signing.web)).map_err(unavailable)?;
    let api = (pressing.connect)(Base::At(viewer.api())).map_err(unavailable)?;
    Ok(Reached {
        viewer,
        web,
        api,
        secrets: pressing.secrets,
    })
}

/// The client secret `sign_in` names, read from the host's secrets.
async fn client_secret<H>(
    reached: &Reached<'_, H>,
    sign_in: &StatusSignIn,
) -> Result<Secret<String>, Box<Answered>> {
    let reference = sign_in
        .client_secret
        .as_ref()
        .ok_or(UNSECRETED)
        .map_err(unavailable)?;
    reached
        .secrets
        .get_boxed(&reference.secret)
        .await
        .map_err(|error| {
            unavailable(format!(
                "the sign-in's client secret could not be read: {error}"
            ))
        })
}

/// Where the forge sends the viewer back: under `[server] url`.
fn callback<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
) -> Result<String, Box<Answered>> {
    let url = serving
        .config
        .server
        .url
        .as_deref()
        .ok_or(UNADDRESSED)
        .map_err(unavailable)?;
    Ok(format!("{}{SIGNED_IN}", url.trim_end_matches('/')))
}

/// The link key, made and kept where the store keeps none, as a secret.
async fn key<S: Store, C, G: Random, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
) -> Result<Secret<String>, Box<Answered>> {
    let keys = serving
        .ports
        .store
        .link_keys()
        .ok_or(KEYLESS)
        .map_err(forbidden)?;
    let made = serving
        .ports
        .signer
        .bytes(RANDOM)
        .ok()
        .map(|bytes| encode_hex(&bytes));
    kept_key(keys, made)
        .await
        .map(|key| Secret::named(NAME, key.key))
        .map_err(unavailable)
}

/// A new random value, in lowercase hex.
fn drawn<S, C, G: Random, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
) -> Result<String, Box<Answered>> {
    serving
        .ports
        .signer
        .bytes(RANDOM)
        .ok()
        .map(|bytes| encode_hex(&bytes))
        .ok_or(RANDOMLESS)
        .map_err(unavailable)
}

/// What `pending` is sealed under and bound to: the link key, for the
/// pending purpose, bound to `sign_in`'s source.
fn sealing(sign_in: &StatusSignIn) -> Sealing<'_> {
    Sealing::new(PENDING_PURPOSE, sign_in.source.as_str().as_bytes())
}

/// The `Set-Cookie` value keeping `pending` sealed for `lasts`, sent back
/// on the forge's redirect too.
async fn sealed<S: Store, C, G: Sealer + Random, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    pending: &Pending,
    lasts: SignedDuration,
) -> Result<String, Box<Answered>> {
    let key = key(serving).await?;
    let sealed = sealed_with(
        serving.ports.signer,
        &key,
        sealing(sign_in),
        &pending.plain(),
    )
    .await
    .map_err(|error| unavailable(format!("the pending sign-in could not be sealed: {error}")))?;
    Held::Pending(sealed)
        .fitted(lasts, false)
        .ok_or_else(|| unavailable(LONG_PENDING))
}

/// The pending sign-in `inbound`'s cookie keeps sealed under the kept key,
/// where it has not ended.
async fn pending<S: Store, C: Clock, G: Sealer + Random, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Pending, Box<Answered>> {
    let Some(Held::Pending(sealed)) =
        carried(inbound.headers).and_then(|value| Held::parse(value.expose()))
    else {
        return Err(forbidden(UNPENDING));
    };
    let key = key(serving).await?;
    let opened = opened_with(serving.ports.signer, &key, sealing(sign_in), &sealed).await;
    let now = serving.ports.clock.now();
    opened
        .ok()
        .and_then(|opened| Pending::read(opened.expose()))
        .filter(|pending| pending.until() > now)
        .ok_or(UNPENDING)
        .map_err(forbidden)
}

/// `answered` carrying `cookie`, where there is one, as its one
/// `Set-Cookie`.
fn cookied(mut answered: Answered, cookie: Option<String>) -> Answered {
    answered
        .reply
        .headers
        .extend(cookie.map(|cookie| ("set-cookie".to_owned(), cookie)));
    answered
}

/// `lasts` from `now`, to the second.
fn until(now: Timestamp, lasts: SignedDuration) -> Timestamp {
    now.checked_add(lasts)
        .and_then(|until| Timestamp::from_second(until.as_second()))
        .unwrap_or(Timestamp::MAX)
}

/// Whether `inbound` is posted by the page's own site: the browser says
/// so, or, where it says nothing, the origin it names is the host asked.
fn same_site(inbound: &Inbound<'_>) -> bool {
    match inbound.header("sec-fetch-site") {
        Some(site) => site == "same-origin",
        None => inbound
            .header("origin")
            .and_then(|origin| origin.split_once("://"))
            .is_some_and(|(_, authority)| authority == inbound.host()),
    }
}

/// The refusal of a request a viewer may not make, for `why`.
fn forbidden(why: impl Into<String>) -> Box<Answered> {
    Box::new(refusal(status::FORBIDDEN, why))
}

/// The refusal of a request herald cannot answer now, for `why`.
fn unavailable(why: impl Into<String>) -> Box<Answered> {
    Box::new(refusal(status::UNAVAILABLE, why))
}

/// The refusal of a sign-in the forge could not be asked for, or refused.
fn unpolled(unpolled: Unpolled) -> Box<Answered> {
    forbidden(unpolled.into_reason())
}

/// The answer a refusal gives.
fn unboxed(refused: Box<Answered>) -> Answered {
    *refused
}
