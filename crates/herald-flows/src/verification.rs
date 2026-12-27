//! Inbound requests verified as their senders' and admitted once before a
//! parser reads them (ADR-0007, ADR-0013).

use std::fmt;

use herald_core::Inbound;
use herald_core::itself::USER_AGENT;
use herald_dest_fediverse::{inbox, rules};
use herald_ports::{Admitted, Answering as _, Deliveries, Keyring, KnownKey, Store, StoreError};
use jiff::{SignedDuration, Timestamp};
use lunarlight_activitypub::{
    Delivery, Error, Found, Kind, Owned, Rules, Signed, answered, fetch, key,
};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Digest, PublicKey, Verifier, encode_hex};
use lunarlight_http::{Headers, Http};
use lunarlight_secret::Secret;
use lunarlight_signature::cavage;
use lunarlight_signature::cavage::SignatureError;
use lunarlight_webhook::{Refused, Scheme, verify};

/// When an inbound request is checked, and the bounds it is held to.
#[derive(Debug, Clone, Copy)]
pub struct Checking<'a> {
    /// The time it is checked at.
    pub now: Timestamp,
    /// What it may carry and still be checked.
    pub bounds: &'a Inbound,
}

/// The time a request is checked at, as the clock its signed time is judged
/// by.
struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// Where a service posts its requests, and how herald knows them as its.
#[derive(Debug, Clone, Copy)]
pub struct Posting<'a> {
    /// The endpoint, by its name in the config.
    pub to: &'a str,
    /// How the service signs what it posts.
    pub scheme: Scheme<'static>,
    /// The key it is checked with, as the service writes it.
    pub key: &'a str,
}

/// Where an activity was sent, as the driver read it from the request itself
/// and from its config, never from the sender's headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Addressed<'a> {
    /// The path with its query, as it was sent.
    pub path: &'a str,
    /// The host herald serves, from its config, which the signed `Host`
    /// must be.
    pub audience: &'a str,
}

/// Why an inbound request is not let through to a parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejected {
    /// Its signed timestamp lies outside the replay window, this wide either
    /// way.
    Stale {
        /// The replay window.
        window: SignedDuration,
    },
    /// It is no activity its sender signed as an inbox takes one.
    Untaken(Error),
    /// It is not in the form its service signs a request in.
    Unread(Refused),
    /// Its signature is not its sender's.
    Forged,
    /// The key it would be checked with is not written in its form.
    Unkeyed,
    /// It was delivered before, and is taken for a replay (ADR-0013).
    Replayed,
    /// The store could not say whether it was delivered before, so it is
    /// not let through.
    Unadmitted {
        /// Why the store could not answer.
        reason: String,
    },
    /// The key its signature names could not be read from that key's
    /// document.
    Unfetched {
        /// Why not.
        reason: String,
    },
    /// It names an actor other than the owner of the key that signed it, or
    /// has its own id on another origin than that actor.
    Impersonated,
    /// The keys its signature is checked with could not be read or kept, so
    /// it is not let through.
    Unkept {
        /// Why not.
        reason: String,
    },
    /// Its body is larger than its destination reads.
    Oversized,
    /// The bearer token it carries does not hold, as this says of it.
    Unvouched(&'static str),
    /// The bearer token it carries is signed by a key its issuer does not
    /// endorse for what herald takes.
    Unendorsed,
}

/// Where the keys activities were checked with are kept, and how long one
/// is used before its document is read again.
#[derive(Debug)]
pub struct Keys<'a, K> {
    /// Where they are kept.
    pub keyring: &'a K,
    /// How long one is used before its document is read again.
    pub refreshed: SignedDuration,
    /// How long after one is read an activity that does not hold under it
    /// is refused rather than having it read again.
    pub reread: SignedDuration,
}

impl<K: Keyring> Keys<'_, K> {
    /// Every key read longer ago than its refresh at `now`, forgotten.
    ///
    /// # Errors
    ///
    /// When the keys could not be forgotten.
    pub async fn sweep(&self, now: Timestamp) -> Result<(), StoreError> {
        let before = now.checked_sub(self.refreshed).unwrap_or(Timestamp::MIN);
        kept_nowhere(self.keyring.forget_before(before).await)
    }
}

/// A request [`verified`] let through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Verified {
    /// What it is delivered as, as its signature covers it, where its scheme
    /// names its deliveries.
    pub delivery: Option<String>,
    /// Who signed it, where its scheme names a signer: the actor owning the
    /// key an ActivityPub activity is signed with, which is the activity's
    /// own actor.
    pub signer: Option<String>,
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale { window } => write!(
                f,
                "the request was signed more than {} minutes from now, so it is taken for a replay; check that the sender's clock and herald's are set right",
                window.as_mins()
            ),
            Self::Untaken(error) => error.fmt(f),
            Self::Unread(refused) => refused.fmt(f),
            Self::Forged => f.write_str("the request's signature is not its sender's"),
            Self::Unkeyed => f.write_str(
                "the key the request is checked with is not written in its form, so no request is let through",
            ),
            Self::Replayed => f.write_str("the request was delivered before, so it is taken for a replay"),
            Self::Unadmitted { reason } => write!(
                f,
                "the store could not say whether the request was delivered before, so it is not let through: {reason}"
            ),
            Self::Unfetched { reason } => write!(
                f,
                "the key the activity is signed with could not be read: {reason}"
            ),
            Self::Impersonated => f.write_str(
                "the activity names an actor other than the owner of the key that signed it, or has its id on another origin",
            ),
            Self::Unkept { reason } => write!(
                f,
                "the keys activities are checked with could not be read or kept, so the activity is not let through: {reason}"
            ),
            Self::Oversized => f.write_str("the request's body is larger than its destination reads"),
            Self::Unvouched(why) => write!(f, "the request's bearer token {why}"),
            Self::Unendorsed => f.write_str(
                "the request's bearer token is signed by a key its issuer does not endorse for what herald takes",
            ),
        }
    }
}

/// Whether a request that `posting` describes, with its `headers` and raw
/// `body`, is signed as `checking` holds it by the holder of the endpoint's
/// key: a shared secret, or the sender's public key (ADR-0007). Only a
/// request this lets through may reach a parser. An ActivityPub activity is
/// checked by [`activity_verified`], which reads the key its signature names
/// and holds its actor to that key's owner.
///
/// Its delivery is named by the endpoint and by what its signature covers,
/// so one request posted to two endpoints is a delivery to each.
///
/// # Errors
///
/// Why the request is rejected.
pub async fn verified<V: Verifier>(
    verifier: &V,
    posting: Posting<'_>,
    headers: &[(&str, &str)],
    body: &[u8],
    checking: Checking<'_>,
) -> Result<Verified, Rejected> {
    let bounds = checking.bounds;
    let scheme = posting
        .scheme
        .tolerance(bounds.replay_window)
        .most_signatures(bounds.signatures);
    let held = verify(
        verifier,
        &scheme,
        &Headers::received(headers.iter().copied()),
        body,
        &Secret::new(posting.key).into(),
        &At(checking.now),
    )
    .await
    .map_err(|refused| match refused {
        Refused::WrongSignature => Rejected::Forged,
        Refused::UnusableKey => Rejected::Unkeyed,
        Refused::OutsideTolerance { .. } => Rejected::Stale {
            window: bounds.replay_window,
        },
        refused => Rejected::Unread(refused),
    })?;
    Ok(Verified {
        delivery: held.id().map(|id| format!("{}:{id}", posting.to)),
        signer: None,
    })
}

/// The method an activity is delivered by.
const METHOD: &str = "POST";

/// Whether an ActivityPub activity sent to `addressed`, with its `headers`
/// and raw `body`, is signed as `checking` holds it by the key its signature
/// names, served as ActivityPub JSON read from that key's document through
/// `http`, which reaches only public addresses, and names that key's owner
/// as its actor, with its own id, where it has one, on that actor's origin
/// (ADR-0007). A key whose own document names its owner is that owner's only
/// where the owner's own document lists it. A key `keys` keeps, read within
/// its refresh, is used without reading its document again; where the
/// activity does not hold under it, its document is read again, as a key
/// rotated since, unless it was read within `keys.reread`, when the activity
/// is refused. Only an activity this lets through may reach a parser.
///
/// # Errors
///
/// Why the activity is rejected.
pub async fn activity_verified<V: Verifier, H: Http, K: Keyring>(
    verifier: &V,
    http: &H,
    keys: &Keys<'_, K>,
    addressed: Addressed<'_>,
    headers: &[(&str, &str)],
    body: &[u8],
    checking: Checking<'_>,
) -> Result<Verified, Rejected> {
    let Checking { now, bounds } = checking;
    let headers = Headers::received(headers.iter().copied());
    let delivery = Delivery {
        method: METHOD,
        path: addressed.path,
        headers: &headers,
        body,
    };
    let (signed, delivery) = inbox(addressed.audience, bounds)
        .check(delivery, &At(now))
        .and_then(|signed| {
            let name = signed_as(&signed, addressed, &headers)?;
            Ok((signed, name))
        })
        .map_err(|error| untaken(error, bounds))?;
    let named = signed.key_id();
    let unkept = |error: StoreError| Rejected::Unkept {
        reason: error.to_string(),
    };
    let within = |fetched: Timestamp, long: SignedDuration| {
        fetched.checked_add(long).is_ok_and(|until| until > now)
    };
    let kept = kept_nowhere(keys.keyring.known(named).await)
        .map_err(unkept)?
        .filter(|known| within(known.fetched, keys.refreshed))
        .and_then(|known| Some((owned(named, &known)?, known.fetched)));
    let activity = rules(body.len());
    if let Some((owned, fetched)) = kept {
        let checked = held(verifier, &signed, &owned, &activity)
            .await
            .map_err(|error| untaken(error, bounds));
        if checked.is_ok() || within(fetched, keys.reread) {
            return checked.map(|signer| named_by(&delivery, signer));
        }
    }
    let owned = read_key(http, named, bounds).await?;
    let known = KnownKey {
        owner: owned.actor().to_owned(),
        pem: owned.key().to_pem(),
        fetched: now,
    };
    kept_nowhere(keys.keyring.know(named, &known).await).map_err(unkept)?;
    held(verifier, &signed, &owned, &activity)
        .await
        .map(|signer| named_by(&delivery, signer))
        .map_err(|error| untaken(error, bounds))
}

/// What `signed` signs, as the SHA-256 in hex of its signing string: its
/// target, its host, its date and its body's digest, all of which it covers.
/// The signature's own bytes name no delivery, as whoever sees an ECDSA
/// signature can write another that holds as well.
fn signed_as(
    signed: &Signed<'_>,
    addressed: Addressed<'_>,
    headers: &Headers,
) -> Result<String, Error> {
    let request = cavage::Request {
        method: METHOD,
        target: &format!("https://{}{}", addressed.audience, addressed.path),
        headers,
    };
    let string = signed.presented().signing_string(&request)?;
    Ok(encode_hex(Digest::of(string.expose()).as_bytes()))
}

/// An activity let through as `delivery`, sent by `signer`.
fn named_by(delivery: &str, signer: String) -> Verified {
    Verified {
        delivery: Some(delivery.to_owned()),
        signer: Some(signer),
    }
}

/// The key `named` as herald keeps it, where what is kept still reads as one.
fn owned(named: &str, known: &KnownKey) -> Option<Owned> {
    let key = PublicKey::from_pem(&known.pem).ok()?;
    Owned::kept(named, &known.owner, key, &rules(0)).ok()
}

/// Why an activity `error` refuses is not let through, held to `bounds`.
fn untaken(error: Error, bounds: &Inbound) -> Rejected {
    match (error.reason(), error.signature()) {
        (Kind::Forged, _) => Rejected::Forged,
        (Kind::Impersonated, _) => Rejected::Impersonated,
        (_, Some(SignatureError::Refused(cavage::Refused::Early | cavage::Refused::Stale))) => {
            Rejected::Stale {
                window: bounds.replay_window,
            }
        }
        _ => Rejected::Untaken(error),
    }
}

/// The key `named` names, read from its document through `http`, and its
/// owner, confirmed by the owner's own document where the key's names it.
async fn read_key<H: Http>(http: &H, named: &str, bounds: &Inbound) -> Result<Owned, Rejected> {
    let unfetched = |reason: String| Rejected::Unfetched { reason };
    let unread = |error: Error| match error.reason() {
        Kind::BadKey => Rejected::Unkeyed,
        _ => unfetched(error.to_string()),
    };
    let rules = rules(bounds.document);
    let document = fetched(http, named, bounds).await.map_err(unfetched)?;
    match key(&document, named, &rules).map_err(unread)? {
        Found::Held(owned) => Ok(owned),
        Found::Claimed(claimed) => {
            let owner = fetched(http, claimed.owner(), bounds)
                .await
                .map_err(unfetched)?;
            claimed.confirm(&owner, &rules).map_err(unread)
        }
    }
}

/// The sender of `signed`, where it holds under `owned`, and its activity,
/// read as `rules` say, names that key's owner as its actor, with its own id
/// on that actor's origin.
async fn held<V: Verifier>(
    verifier: &V,
    signed: &Signed<'_>,
    owned: &Owned,
    rules: &Rules,
) -> Result<String, Error> {
    let sender = signed.verify(verifier, owned, rules).await?;
    Ok(sender.actor().to_owned())
}

/// The document `id` names, read through `http`, no further than `bounds`
/// let a document be read.
pub(crate) async fn fetched<H: Http>(
    http: &H,
    id: &str,
    bounds: &Inbound,
) -> Result<Vec<u8>, String> {
    let rules = rules(bounds.document);
    let request = fetch(id, &rules, USER_AGENT).map_err(|error| error.to_string())?;
    let response = http
        .answer(request)
        .await
        .map_err(|error| error.to_string())?;
    answered(&response, &rules)
        .map(<[u8]>::to_vec)
        .map_err(|error| error.to_string())
}

/// Admits a request `verified` let through, by the delivery it names among
/// those kept under `namespace`, at `now` (ADR-0013). A request whose
/// scheme names no delivery, or a store
/// that keeps none, admits it, and the ledger skips what a replay would
/// announce.
///
/// # Errors
///
/// [`Rejected::Replayed`] for a delivery admitted before, and
/// [`Rejected::Unadmitted`] where the store cannot answer.
pub async fn admitted<S: Store>(
    store: &S,
    admitting: Admission,
    namespace: &'static str,
    verified: &Verified,
    now: Timestamp,
) -> Result<(), Rejected> {
    let Some(delivery) = &verified.delivery else {
        return Ok(());
    };
    admission(
        store.deliveries().admit(namespace, delivery, now).await,
        admitting,
    )
}

/// Whether a request's delivery is let through once, or again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Admission {
    /// Once: a delivery seen before is a replay, refused.
    #[default]
    Once,
    /// Again: the request is one a driver answered and handed itself again
    /// to work, as the Lambda does, so a delivery seen before is let
    /// through.
    Again,
}

/// What a store's answer to admitting a delivery lets through.
fn admission(answer: Result<Admitted, StoreError>, admitting: Admission) -> Result<(), Rejected> {
    match answer {
        Ok(Admitted::Fresh) | Err(StoreError::Unsupported { .. }) => Ok(()),
        Ok(Admitted::Seen) if admitting == Admission::Again => Ok(()),
        Ok(Admitted::Seen) => Err(Rejected::Replayed),
        Err(error) => Err(Rejected::Unadmitted {
            reason: error.to_string(),
        }),
    }
}

/// Forgets the delivery, among those kept under `namespace`, of a request
/// [`admitted`] let through whose processing failed, so the sender's next
/// delivery of it is admitted (ADR-0013).
///
/// # Errors
///
/// Where the store cannot forget it.
pub async fn released<S: Store>(
    store: &S,
    namespace: &'static str,
    verified: &Verified,
) -> Result<(), StoreError> {
    let Some(delivery) = &verified.delivery else {
        return Ok(());
    };
    kept_nowhere(store.deliveries().release(namespace, delivery).await)
}

/// What a store's `answer` leaves to report: a store that keeps none of
/// what it was asked for has nothing to forget, keep or find.
fn kept_nowhere<T: Default>(answer: Result<T, StoreError>) -> Result<T, StoreError> {
    match answer {
        Err(StoreError::Unsupported { .. }) => Ok(T::default()),
        answer => answer,
    }
}
