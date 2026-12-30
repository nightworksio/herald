//! The status page read by the forge's sign-in: a viewer signed in by the
//! forge's device flow or its web redirect, through the one forge source
//! the config names, by Lunarlight's sign-in that keeps nothing in a
//! store: a pending sign-in and the viewer's session are each sealed in a
//! cookie of its own under the link key, and the repositories the viewer
//! administers are read once with their own token (ADR-0157).

use std::collections::BTreeSet;
use std::sync::Arc;

use herald_config::StatusSignIn;
use herald_core::itself::USER_AGENT;
use herald_core::{form_field, media, status};
use herald_kinds::{ELSEWHERE, Unpolled, Viewer, Viewing};
use herald_pages::{
    AT_FIELD, CODE_FIELD, COOKIE, DEVICE_COOKIE, Linked, SIGN_IN_COOKIE, SIGNED_IN, Viewed, named,
};
use herald_ports::{Activity as _, Base, LinkKeys as _, OperatorToken, Store};
use http::{HeaderMap, HeaderName, HeaderValue, Uri};
use lunarlight_clock::Clock;
use lunarlight_crypto::{JwkSet, Sealer, SharedKey, Verifier, encode_hex};
use lunarlight_http::{Http, HttpError, Request, Response, SetCookie, cookies};
use lunarlight_rand::Random;
use lunarlight_secret::{DynSecrets, Secret};
use lunarlight_signin::{
    Callback, CookieKeys, IrrevocableSessions, ReplayablePolled, ReplayableProvider, SignInRefusal,
    SignedIn,
};

use super::replies::{Answered, LOCATION, refusal, replied};
use super::{Inbound, Route, Serving};
use crate::budget::Budgeted;
use crate::status_link::{NAME, kept_key, unread};

/// How many random bytes a key is drawn from.
const RANDOM: usize = 32;

/// What a sign-in is refused with where the store keeps no records.
const KEYLESS: &str = "the status page's sign-in was asked for where the store keeps no key to sign a viewer in under";

/// What a sign-in is refused with where the host reads no secrets for it.
const UNREACHED: &str = "this host signs no viewer in at the forge";

/// What a sign-in is refused with where the request is not the page's own.
const CROSS_SITE: &str = "the status page's sign-in was posted from another site, or named none";

/// What a sign-in is refused with where no pending sign-in of its flow is
/// carried, or it ended.
const UNPENDING: &str = "the status page's sign-in was asked after with no pending sign-in, or one that ended or is not sealed under the kept key";

/// What a Done press is refused with where its form carries no code.
const UNCODED_FORM: &str = "the status page's Done form carried no code to show again";

/// What a redirect back is refused with where its state is not the pending
/// sign-in's.
const UNSTATED: &str = "the forge sent the viewer back with no state, or not the pending sign-in's";

/// What a redirect back is refused with where it carries no one code.
const UNCODED: &str = "the forge sent the viewer back with no one code";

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

/// What a sign-in is refused with where this host drew no random bytes or
/// sealed nothing.
const UNSEALED: &str =
    "nothing could be drawn at random or sealed on this host, so nobody was signed in";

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

/// The forge asked as herald, whose name each request carries.
struct Named<H>(H);

impl<H: Http> Http for Named<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.0.send(request.identified(USER_AGENT)).await
    }
}

/// The reply to `inbound`, which came by `route`, where the page is read by
/// `sign_in`.
pub(super) async fn signing<S: Store, C: Clock, G: Sealer + Random, V: Verifier, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    route: Route,
    inbound: &Inbound<'_>,
) -> Answered {
    let answered = match route {
        Route::SignInByDevice => device(serving, sign_in, inbound).await,
        Route::SignInDone => done(serving, sign_in, inbound).await,
        Route::SignInByRedirect => redirect(serving, sign_in).await,
        _ => called_back(serving, sign_in, inbound).await,
    };
    answered.unwrap_or_else(|refused| *refused)
}

/// The viewer `inbound`'s session holds, where it carries one sealed under
/// the kept key, begun through `sign_in`'s source, and still signed in.
///
/// # Errors
///
/// The key could not be read, or seals no cookie.
pub(super) async fn viewer<S: Store, C: Clock, G: Sealer, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Option<Viewed>, Box<Answered>> {
    let named = |(name, value): &(&str, &str)| {
        name.eq_ignore_ascii_case("cookie") && cookies(value).iter().any(|(name, _)| name == COOKIE)
    };
    if !inbound.headers.iter().any(named) {
        return Ok(None);
    }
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
    let sessions = sessions(sealing(key.value.key)?, sign_in)?;
    let loaded = sessions
        .load(serving.ports.signer, serving.ports.clock, &headers(inbound))
        .await;
    Ok(loaded
        .ok()
        .flatten()
        .filter(|session| session.subject() == sign_in.source.as_str())
        .and_then(|session| Viewed::read(session.holds()?.expose())))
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

/// A device code asked for the viewer and shown with a Done form, the
/// device code sealed in its cookie.
async fn device<S: Store, C: Clock, G: Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Answered, Box<Answered>> {
    if !same_site(inbound) {
        return Err(forbidden(CROSS_SITE));
    }
    let reached = reached(serving, sign_in)?;
    let provider = provider(&reached, "", None, keys(serving).await?)?;
    let begun = provider
        .begin_device(
            serving.ports.signer,
            &asked(serving, &reached),
            serving.ports.clock,
        )
        .await;
    let begun = taken(begun)?;
    let at = begun.verification_uri();
    if !reached.viewer.signing().is_ok_and(|named| named.serves(at)) {
        return Err(forbidden(ELSEWHERE));
    }
    let html = linked(serving).device((begun.user_code().expose(), at), false);
    Ok(cookied(
        replied(status::OK, media::HTML, html),
        [begun.cookie()],
    ))
}

/// The forge asked whether the viewer entered the code their cookie holds
/// the device's half of: the viewer signed in where they did, shown the
/// code again where they have not.
async fn done<S: Store, C: Clock, G: Sealer + Random, V: Verifier, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Answered, Box<Answered>> {
    if !same_site(inbound) {
        return Err(forbidden(CROSS_SITE));
    }
    let field = |name| {
        form_field(inbound.body, name)
            .filter(|value| !value.is_empty())
            .ok_or(UNCODED_FORM)
            .map_err(forbidden)
    };
    let (code, at) = (field(CODE_FIELD)?, field(AT_FIELD)?);
    let reached = reached(serving, sign_in)?;
    if !reached
        .viewer
        .signing()
        .is_ok_and(|named| named.serves(&at))
    {
        return Err(forbidden(ELSEWHERE));
    }
    let keys = keys(serving).await?;
    let polled = provider(&reached, "", None, keys.clone())?
        .poll_device(
            serving.ports.signer,
            &asked(serving, &reached),
            serving.verifier,
            serving.ports.clock,
            &headers(inbound),
            &JwkSet::default(),
        )
        .await;
    match polled {
        Ok(ReplayablePolled::Pending { cookie, .. }) => {
            let html = linked(serving).device((&code, &at), true);
            Ok(cookied(replied(status::OK, media::HTML, html), &cookie))
        }
        Ok(ReplayablePolled::SignedIn(by)) => signed(serving, sign_in, &reached, (keys, &by)).await,
        Err(refused @ SignInRefusal::Denied { .. }) => Err(Box::new(cookied(
            *unsigned(&refused),
            &ended(DEVICE_COOKIE),
        ))),
        Err(refused) => Err(unsigned(&refused)),
    }
}

/// The viewer sent to the forge's authorize page, the state and the PKCE
/// verifier they are to come back with sealed in their cookie.
async fn redirect<S: Store, C: Clock, G: Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
) -> Result<Answered, Box<Answered>> {
    let reached = reached(serving, sign_in)?;
    let callback = callback(serving)?;
    let provider = provider(&reached, &callback, None, keys(serving).await?)?;
    let signer = serving.ports.signer;
    let begun = provider.begin(signer, signer, serving.ports.clock).await;
    let begun = taken(begun)?;
    let mut answered = replied(status::SEE_OTHER, media::TEXT, "");
    answered
        .reply
        .headers
        .push((LOCATION.to_owned(), begun.url().expose().clone()));
    Ok(cookied(answered, [begun.cookie()]))
}

/// The viewer the forge sent back with a code and their pending sign-in's
/// state signed in, the code exchanged with the client secret and the
/// verifier.
async fn called_back<S: Store, C: Clock, G: Sealer + Random, V: Verifier, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    inbound: &Inbound<'_>,
) -> Result<Answered, Box<Answered>> {
    let target = format!("{SIGNED_IN}?{}", inbound.query.unwrap_or_default());
    let target: Uri = target.parse().map_err(|_| forbidden(UNSTATED))?;
    let reached = reached(serving, sign_in)?;
    let callback = callback(serving)?;
    let secret = client_secret(&reached, sign_in).await?;
    let keys = keys(serving).await?;
    let by = provider(&reached, &callback, Some(secret), keys.clone())?
        .finish(
            serving.ports.signer,
            &asked(serving, &reached),
            serving.verifier,
            serving.ports.clock,
            &Callback::new(&target, &headers(inbound)),
            &JwkSet::default(),
        )
        .await;
    let by = taken(by)?;
    signed(serving, sign_in, &reached, (keys, &by)).await
}

/// The viewer who signed in at the forge as `by` signed in here: the
/// repositories they administer among those the record names read once with
/// their token, and held by a session for as long as `sign_in` says.
async fn signed<S: Store, C: Clock, G: Sealer + Random, V, H: Http, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    sign_in: &StatusSignIn,
    reached: &Reached<'_, H>,
    (keys, by): (CookieKeys, &SignedIn),
) -> Result<Answered, Box<Answered>> {
    let sessions = sessions(keys, sign_in)?;
    let host = reached.viewer.host();
    let token = OperatorToken::new(by.token().access_token().expose().clone());
    let repositories = administered(serving, (sign_in, reached, &host), &token).await?;
    let held = Secret::new(Viewed { host, repositories }.held());
    let signer = serving.ports.signer;
    let subject = sign_in.source.as_str();
    let started = sessions
        .start(signer, signer, serving.ports.clock, subject, Some(&held))
        .await;
    match started {
        Ok(started) => Ok(cookied(
            replied(status::OK, media::HTML, linked(serving).signed_in()),
            [started.cookie(), by.cleared()],
        )),
        Err(SignInRefusal::Overfull { .. }) => {
            let ended = sessions.cleared().ok();
            Err(Box::new(cookied(
                *forbidden(OVERFULL),
                ended.iter().chain([by.cleared()]),
            )))
        }
        Err(refused) => Err(unsigned(&refused)),
    }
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

/// The forge asked for `reached`'s viewer, within the run's budget.
fn asked<'r, S, C: Clock, G, V, H: Http, P, K>(
    serving: &'r Serving<'_, S, C, G, V, H, P, K>,
    reached: &'r Reached<'_, H>,
) -> Named<Budgeted<'r, H, C>> {
    Named(Budgeted::new(
        &reached.web,
        serving.ports.budget,
        serving.ports.clock,
    ))
}

/// The forge as a provider that sends a viewer back to `callback`, asked as
/// the client holding `secret` where there is one, each pending sign-in
/// sealed under `keys`.
fn provider<H>(
    reached: &Reached<'_, H>,
    callback: &str,
    secret: Option<Secret<String>>,
    keys: CookieKeys,
) -> Result<ReplayableProvider, Box<Answered>> {
    let provider = reached
        .viewer
        .provider(callback, secret)
        .map_err(|unpolled| unavailable(unpolled.into_reason()))?;
    let provider = provider
        .cookie(SIGN_IN_COOKIE)
        .and_then(|provider| provider.device_cookie(DEVICE_COOKIE));
    Ok(ReplayableProvider::new(taken(provider)?, keys))
}

/// The sessions of viewers signed in as `sign_in` says, sealed under
/// `keys`.
fn sessions(
    keys: CookieKeys,
    sign_in: &StatusSignIn,
) -> Result<IrrevocableSessions, Box<Answered>> {
    let sessions = IrrevocableSessions::new(keys)
        .cookie(COOKIE)
        .and_then(|sessions| {
            sessions
                .strict()
                .lasts(sign_in.signed_in_for.unsigned_abs())
        });
    taken(sessions)
}

/// What the sign-in's cookies are sealed under: the link key, made and kept
/// where the store keeps none.
async fn keys<S: Store, C, G: Random, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
) -> Result<CookieKeys, Box<Answered>> {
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
    let kept = kept_key(keys, made).await.map_err(unavailable)?;
    sealing(kept.key)
}

/// The link key `key` as the key cookies are sealed under.
fn sealing(key: String) -> Result<CookieKeys, Box<Answered>> {
    let key = SharedKey::from_text(&Secret::named(NAME, key))
        .map_err(|error| unavailable(error.to_string()))?;
    taken(CookieKeys::new(key))
}

/// The headers `inbound` carries, but for those no header can be.
fn headers(inbound: &Inbound<'_>) -> HeaderMap {
    inbound
        .headers
        .iter()
        .filter_map(|(name, value)| {
            let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
            Some((name, HeaderValue::from_str(value).ok()?))
        })
        .fold(HeaderMap::new(), |mut headers, (name, value)| {
            headers.append(name, value);
            headers
        })
}

/// `answered` setting each of `set`.
fn cookied<'c>(mut answered: Answered, set: impl IntoIterator<Item = &'c SetCookie>) -> Answered {
    let set = set.into_iter().map(|cookie| {
        (
            "set-cookie".to_owned(),
            cookie.header().expose().to_string(),
        )
    });
    answered.reply.headers.extend(set);
    answered
}

/// The cookie that takes the one named `name` away from the browser.
fn ended(name: &str) -> Option<SetCookie> {
    let cookie = SetCookie::new(name, Secret::new(String::new()));
    let cookie = cookie.and_then(|cookie| cookie.path("/")).ok()?;
    Some(cookie.max_age(0).http_only().secure())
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

/// The refusal of a repository the forge could not be asked for.
fn unpolled(unpolled: Unpolled) -> Box<Answered> {
    forbidden(unpolled.into_reason())
}

/// What Lunarlight answered.
///
/// # Errors
///
/// Its refusal, as [`unsigned`] answers it.
fn taken<T>(answered: Result<T, SignInRefusal>) -> Result<T, Box<Answered>> {
    answered.map_err(|refused| unsigned(&refused))
}

/// The refusal of a sign-in Lunarlight refused as `refused`.
fn unsigned(refused: &SignInRefusal) -> Box<Answered> {
    match refused {
        SignInRefusal::NoFlow | SignInRefusal::FlowExpired => forbidden(UNPENDING),
        SignInRefusal::State => forbidden(UNSTATED),
        SignInRefusal::Callback { .. } => forbidden(UNCODED),
        SignInRefusal::Unrandom => unavailable(UNSEALED),
        SignInRefusal::Overfull { .. } => unavailable(LONG_PENDING),
        SignInRefusal::Setting { .. } => unavailable(refused.to_string()),
        _ => forbidden(format!("the forge signed nobody in: {refused}")),
    }
}
