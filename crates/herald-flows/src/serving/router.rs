//! What answers each route herald serves (ADR-0155).

use herald_core::status;
use herald_kinds::Endpoint;
use herald_pages::{CRAB_PNG, MARK_PNG};
use herald_ports::{Keyring, Store};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_http::Http;
use lunarlight_rand::Random;

use super::actors::{actor, counted, documented, domain, fingered, inboxed, noted, outboxed};
use super::apps::{posted, standing};
use super::discovery::{discovered, nodeinfo, nodeinfo_links};
use super::feeds::{feed, signed};
use super::front::{archived, pictured, rooted};
use super::handing::{handed_over, offered};
use super::inbox::pushed;
use super::replies::{Answered, Reply, gone, missing, refusal, text_reply};
use super::status_page::{paged, signing_in, styled, told};
use super::webhooks::{app_hooked, hooked};
use super::{Inbound, Route, Serving};
use crate::acting::{Acting, Found, Standing};
use crate::command_endpoints::commanded;

/// What the server answers at [`HEALTH`](super::HEALTH).
const UP: &str = "herald is up";

impl Route {
    /// The reply that is the same on every host and for every config, where
    /// the route has one: whether herald is up, and its mark and crab. It
    /// needs no composed herald.
    #[must_use]
    pub fn fixed(self) -> Option<Reply> {
        match self {
            Self::Up => Some(text_reply(status::OK, UP)),
            Self::Mark => Some(pictured(MARK_PNG)),
            Self::Crab => Some(pictured(CRAB_PNG)),
            _ => None,
        }
        .map(|answered| answered.reply)
    }
}

/// The reply to `inbound`, which came by `route` with its path naming
/// `named`, in the order the route's template names them, and the work it
/// leaves. Every webhook and activity is verified and admitted before it is
/// parsed (ADR-0007, ADR-0013), and its work is left for after the reply.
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
    (route, named): (Route, &[&str]),
    inbound: &Inbound<'_>,
) -> Answered {
    let first = named.first().copied().unwrap_or_default();
    let second = named.get(1).copied().unwrap_or_default();
    match route {
        Route::Up | Route::Mark | Route::Crab => fixed(route),
        Route::Root => rooted(serving, inbound).await,
        Route::Releases => archived(serving, inbound, None).await,
        Route::ReleasesOf => archived(serving, inbound, Some(first)).await,
        Route::WebFinger => fingered(serving, inbound).await,
        Route::KeySet => signed(serving, inbound, discovered(serving, inbound).await).await,
        Route::NodeInfoLinks => nodeinfo_links(serving, inbound),
        Route::NodeInfo => nodeinfo(serving, inbound),
        Route::SharedInbox => match domain(serving.connected, inbound.host()) {
            Some(audience) => inboxed(serving, inbound, audience).await,
            None => missing("actor on this host"),
        },
        Route::Actor | Route::ActorInbox | Route::Note | Route::Outbox | Route::Followers => {
            match acting(serving, first, inbound).await {
                Ok(acting) => acted(serving, (route, second), &acting, inbound).await,
                Err(refused) => *refused,
            }
        }
        Route::Feed => signed(serving, inbound, feed(serving, inbound, first).await).await,
        Route::PeerInbox => pushed(serving, inbound, first).await,
        Route::EventPosted => posted(serving, first, inbound).await,
        Route::EventStanding => standing(serving, first, second, inbound).await,
        Route::Interaction => commanded(serving, (Endpoint::Posted, first), &[], inbound).await,
        Route::MatrixTransaction => {
            matrixed(serving, first, &["transactions", second], inbound).await
        }
        Route::MatrixUser => matrixed(serving, first, &["users", second], inbound).await,
        Route::MatrixRoom => matrixed(serving, first, &["rooms", second], inbound).await,
        Route::MatrixPing => matrixed(serving, first, &["ping"], inbound).await,
        Route::AppHook => app_hooked(serving, first, inbound).await,
        Route::Hook => hooked(serving, first, inbound).await,
        Route::HandOver => offered(serving, (first, second)).await,
        Route::HandedOver => handed_over(serving, (first, second), inbound).await,
        Route::Status => paged(serving, inbound).await,
        Route::StatusJson => told(serving, inbound).await,
        Route::StatusStyle => styled(serving),
        Route::SignInByDevice | Route::SignInDone | Route::SignInByRedirect | Route::SignedIn => {
            signing_in(serving, route, inbound).await
        }
        Route::Store => super::store::kept(serving, inbound).await,
    }
}

/// The reply of `route`, which is the same whoever asks.
fn fixed(route: Route) -> Answered {
    route
        .fixed()
        .map_or_else(|| missing("such path"), Answered::from)
}

/// The segments every path of a Matrix application service starts with.
const APPLICATION_SERVICE: [&str; 3] = ["_matrix", "app", "v1"];

/// The reply to what a Matrix homeserver asks the application service of the
/// destination `name` at `rest`.
async fn matrixed<
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P,
    K: Keyring,
>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    name: &str,
    rest: &[&str],
    inbound: &Inbound<'_>,
) -> Answered {
    let path = [&APPLICATION_SERVICE, rest].concat();
    commanded(serving, (Endpoint::Pushed, name), &path, inbound).await
}

/// The actor `name` on the host `inbound` asks, still acting.
///
/// # Errors
///
/// The reply where there is none, or it is gone, or which one it is cannot
/// be told.
async fn acting<'a, S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'a, S, C, G, V, H, P, K>,
    name: &str,
    inbound: &Inbound<'_>,
) -> Result<Acting<'a, H>, Box<Answered>> {
    match actor(serving, name, inbound.host()).await {
        Ok(Found::Acting(acting)) if acting.standing == Standing::Gone => Err(gone()),
        Ok(Found::Acting(acting)) => return Ok(acting),
        Ok(Found::Ambiguous(why)) => Err(text_reply(status::NOT_FOUND, &why)),
        Ok(Found::Missing) => Err(missing("such actor")),
        Err(error) => Err(refusal(status::UNAVAILABLE, error.to_string())),
    }
    .map_err(Box::new)
}

/// The reply to `inbound`, which came by a route of the actor `acting`,
/// naming the Note `key` where the route names one.
async fn acted<S: Store, C: Clock, G: Signer, V: Verifier, H, P: Http, K: Keyring>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (route, key): (Route, &str),
    acting: &Acting<'_, H>,
    inbound: &Inbound<'_>,
) -> Answered {
    let served = acting.actor();
    match route {
        Route::ActorInbox => inboxed(serving, inbound, served.domain()).await,
        Route::Note => noted(serving, served, key).await,
        Route::Outbox => outboxed(serving, served, inbound.query).await,
        Route::Followers => counted(serving, served, acting.destination()).await,
        _ => documented(serving, served).await,
    }
}
