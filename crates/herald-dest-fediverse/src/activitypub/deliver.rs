use herald_core::itself::USER_AGENT;
use herald_core::status;
use herald_core::{
    ActorName, Address, Announcement, Declined, Entry, Facts, Features, Limits, Markup, Measure,
    MentionStyle, Pins, Profile, Sent, Step, Threads, Waits,
};
use herald_ports::{Answered as _, Answering as _, Unread, public_half};
use jiff::Timestamp;
use lunarlight_activitypub::media::ACTIVITY_JSON;
use lunarlight_activitypub::webfinger::Jrd;
use lunarlight_crypto::{Algorithm, CryptoError, Key, Signer};
use lunarlight_http::{Headers, Http, Method, Response};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_signature::cavage::{self, AlgorithmName, Input, Refused, SignatureError, digest};
use lunarlight_signature::digest::Hash;
use serde_json::Value;

use super::documents::{
    accept, actor_document, actor_id, create, deletion, follow, followers_collection, key_id, note,
    note_id, outbox, outbox_page, reject, update, webfinger,
};
use super::options::{ActorOptions, ActorRouteOptions, actor_name, named_actor};
use super::policy::Policy;

/// The HTML of a Note, beside its plain text.
pub const ACTOR_MARKUP: Markup = Markup::HTML;

/// The longest title, in characters.
const TITLE: usize = 500;
/// The longest text of one Note, in characters. A Note holds the whole
/// announcement, so its parts are never posted apart.
const TEXT: usize = 20_000;
/// The most of an inbox's answer read: only its status is used.
const ANSWER: usize = 65_536;
/// An HTTP date, as `Date` carries it.
const HTTP_DATE: &str = "%a, %d %b %Y %H:%M:%S GMT";

/// What a delivery's signature covers, as Mastodon requires it.
const SIGNED: [&str; 5] = [
    cavage::REQUEST_TARGET,
    "host",
    cavage::DATE,
    digest::DIGEST,
    "content-type",
];

/// herald's own actor, announcing for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityPub {
    domain: String,
    origin: String,
    key: Secret<String>,
    route: ActorRouteOptions,
    naming: Option<ActorName>,
    waits: Waits,
    page: usize,
    deliveries: usize,
    policy: Policy,
}

fn refused(reason: impl Into<String>) -> Sent {
    Sent::Refused(reason.into())
}

/// The destination, as herald names it.
pub(crate) const ACTOR: &str = "herald's ActivityPub actor";

fn cannot(what: &'static str) -> Sent {
    refused(
        Declined::Cannot {
            platform: ACTOR,
            what,
        }
        .to_string(),
    )
}

impl ActivityPub {
    /// The actor `route` names on `domain`, served under the path `base`,
    /// signing with `key`.
    #[must_use]
    pub fn new(domain: &str, base: &str, key: Secret<String>, route: ActorRouteOptions) -> Self {
        Self {
            domain: domain.to_owned(),
            origin: format!("{domain}{base}"),
            key,
            naming: route.naming(),
            route,
            waits: Waits::DEFAULT,
            page: ActorOptions::OUTBOX_PAGE,
            deliveries: ActorOptions::DELIVERIES,
            policy: Policy::default(),
        }
    }

    /// The actor, federating as `policy` says.
    #[must_use]
    pub fn governed(self, policy: Policy) -> Self {
        Self { policy, ..self }
    }

    /// Whom the actor federates with, and how many may follow it.
    #[must_use]
    pub const fn policy(&self) -> &Policy {
        &self.policy
    }

    /// The actor, waiting `waits` where an inbox names no wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// The actor's name, whose followers are its recipients.
    #[must_use]
    pub fn actor(&self) -> &str {
        &self.route.actor
    }

    /// The actor's id.
    #[must_use]
    pub fn id(&self) -> String {
        actor_id(&self.origin, &self.route.actor)
    }

    /// The actor `project` announces as, or why it names none, where the
    /// route names one actor per project; none where it announces as one.
    #[must_use]
    pub fn names(&self, project: &str) -> Option<Result<String, String>> {
        Some(named_actor(self.naming.as_ref()?, project))
    }

    /// The actor, announcing as `name`.
    #[must_use]
    pub fn named(&self, name: &str) -> Self {
        Self {
            route: ActorRouteOptions {
                actor: name.to_owned(),
                ..self.route.clone()
            },
            naming: None,
            ..self.clone()
        }
    }

    /// The name of the actor whose id is `id`, where `id` is the id of an
    /// actor served where this one is.
    #[must_use]
    pub fn name_in<'a>(&self, id: &'a str) -> Option<&'a str> {
        id.strip_prefix(&actor_id(&self.origin, ""))
            .filter(|name| actor_name(name).is_ok())
    }

    /// What the destination can do, as the core plans with it.
    #[must_use]
    pub fn profile(&self) -> Profile {
        actor_profile()
    }

    /// Takes `step` of `announcement`. The post is the Note itself, which
    /// herald serves and so needs no request, and a part is carried in it.
    /// A delivery is the Note's `Create`, signed at `now` through `signer`,
    /// posted to one inbox.
    ///
    /// # Errors
    ///
    /// When a delivery got no response at all.
    pub async fn send<H: Http + ?Sized, G: Signer + ?Sized>(
        &self,
        http: &H,
        signer: &G,
        now: Timestamp,
        step: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        match step {
            Step::Post => {
                let note = note_id(
                    &self.origin,
                    &self.route.actor,
                    &announcement.key.to_string(),
                );
                Ok(Sent::Landed(Facts {
                    message: Some(note.clone()),
                    thread: None,
                    permalink: Some(note),
                }))
            }
            Step::Chunk(_) | Step::Edit { .. } | Step::Delete(_) => {
                Ok(Sent::Landed(Facts::default()))
            }
            Step::Deliver(inbox) => {
                self.deliver(http, signer, (now, inbox), announcement, entry)
                    .await
            }
            Step::Rename(_) => Ok(cannot("rename a thread")),
            Step::Crosspost => Ok(cannot("crosspost")),
            Step::OpenThread => Ok(cannot("open a thread")),
            Step::Pin | Step::Unpin => Ok(cannot("pin")),
            Step::Deliveries | Step::Updates(_) | Step::Deletes => {
                Ok(cannot("deliver to every inbox in one request"))
            }
        }
    }

    /// Delivers to `inbox` the Note's `Create`, its `Update` to the
    /// revision `entry` brings it to once the deliveries landed, or its
    /// `Delete` where `entry` withdraws it.
    async fn deliver<H: Http + ?Sized, G: Signer + ?Sized>(
        &self,
        http: &H,
        signer: &G,
        (now, inbox): (Timestamp, &str),
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        let withdrawing = entry
            .wanted
            .as_ref()
            .is_some_and(|wanted| wanted.contains(&Step::Deletes));
        let activity = match (&entry.revision, entry.facts(&Step::Deliveries)) {
            _ if withdrawing => deletion(&self.origin, announcement, &self.route, now),
            (Some(revision), Some(_)) => update(
                &self.origin,
                announcement,
                &self.route,
                (&revision.digest, now),
            ),
            _ => create(&self.origin, announcement, &self.route),
        };
        self.post(http, signer, now, inbox, &activity).await
    }

    /// The domain the actor is served on.
    #[must_use]
    pub fn domain(&self) -> &str {
        &self.domain
    }

    /// The actor's document, as herald serves it at its id, its public key
    /// read from its private key through `signer`.
    ///
    /// # Errors
    ///
    /// When `signer` cannot read the public key.
    pub async fn document<G: Signer + ?Sized>(&self, signer: &G) -> Result<String, CryptoError> {
        let public = public_half(signer, Algorithm::RsaPkcs1Sha256, &self.key).await?;
        Ok(actor_document(
            &self.origin,
            &self.route.actor,
            &public,
            self.policy.manual(),
        )
        .to_string())
    }

    /// What WebFinger answers for the actor.
    #[must_use]
    pub fn finger(&self) -> Jrd {
        webfinger(&self.domain, &self.origin, &self.route.actor)
    }

    /// `announcement`'s Note, as herald serves it at its id.
    #[must_use]
    pub fn note(&self, announcement: &Announcement) -> String {
        note(&self.origin, announcement, &self.route).to_string()
    }

    /// The actor's outbox, holding `total` Notes.
    #[must_use]
    pub fn outbox(&self, total: usize) -> String {
        outbox(&self.origin, &self.route.actor, total).to_string()
    }

    /// The page `page` of the actor's outbox: those of `notes` that are the
    /// actor's own, newest first, and the page after it where `next` names
    /// one.
    #[must_use]
    pub fn outbox_page(&self, page: &str, notes: &[String], next: Option<&str>) -> String {
        let id = self.id();
        let own: Vec<Value> = notes
            .iter()
            .filter_map(|note| serde_json::from_str::<Value>(note).ok())
            .filter(|note| note.get("attributedTo").and_then(Value::as_str) == Some(id.as_str()))
            .collect();
        outbox_page(&self.origin, &self.route.actor, page, &own, next).to_string()
    }

    /// The actor's followers collection, holding how many of `total` follow
    /// it and never who.
    #[must_use]
    pub fn followers(&self, total: usize) -> String {
        followers_collection(&self.origin, &self.route.actor, total).to_string()
    }

    /// How many Notes one page of its outbox holds.
    #[must_use]
    pub const fn outbox_most(&self) -> usize {
        self.page
    }

    /// How many of an announcement's followers' inboxes it delivers to at
    /// once.
    #[must_use]
    pub const fn deliveries(&self) -> usize {
        self.deliveries
    }

    /// The actor, delivering to `deliveries` inboxes at once.
    #[must_use]
    pub fn delivering(self, deliveries: usize) -> Self {
        Self { deliveries, ..self }
    }

    /// The actor, its outbox paged `page` Notes at a time.
    #[must_use]
    pub fn paging(self, page: usize) -> Self {
        Self { page, ..self }
    }

    /// Whether `note`, kept as the Note of the announcement `key`, is this
    /// actor's.
    #[must_use]
    pub fn owns(&self, note: &str, key: &str) -> bool {
        let id = note_id(&self.origin, &self.route.actor, key);
        serde_json::from_str::<Value>(note)
            .is_ok_and(|note| note.get("id").and_then(Value::as_str) == Some(id.as_str()))
    }

    /// The `Accept` of `follow`, a `Follow` of this actor.
    #[must_use]
    pub fn accept(&self, follow: &Value) -> Value {
        accept(&self.origin, &self.route.actor, follow)
    }

    /// The `Follow` of this actor by `follower` whose id is `id`, as one
    /// waiting for the operator is answered.
    #[must_use]
    pub fn follow_of(&self, id: &str, follower: &str) -> Value {
        follow(&self.origin, &self.route.actor, id, follower)
    }

    /// The `Reject` of `follow`, a `Follow` of this actor its policy turns
    /// away.
    #[must_use]
    pub fn reject(&self, follow: &Value) -> Value {
        reject(&self.origin, &self.route.actor, follow)
    }

    /// Posts `activity` to `inbox`, signed by this actor at `now` through
    /// `signer`, and reads the inbox's answer.
    ///
    /// # Errors
    ///
    /// When the inbox gave no response at all.
    pub async fn post<H: Http + ?Sized, G: Signer + ?Sized>(
        &self,
        http: &H,
        signer: &G,
        now: Timestamp,
        inbox: &str,
        activity: &Value,
    ) -> Result<Sent, Unread> {
        let Some(host) = addressed(inbox) else {
            return Ok(refused(format!(
                "\"{inbox}\" is not an https inbox, so nothing was delivered to it"
            )));
        };
        let body = activity.to_string();
        let carried = [
            ("Content-Type", ACTIVITY_JSON.to_owned()),
            ("Date", now.strftime(HTTP_DATE).to_string()),
            ("Digest", digest::field(Hash::Sha256, body.as_bytes())),
        ];
        let covered = [("Host", host)].into_iter().chain(carried.clone());
        let headers = Headers::received(covered);
        let key = key_id(&self.origin, &self.route.actor);
        let signature = match self.signed(signer, &key, inbox, &headers).await {
            Ok(signature) => signature,
            Err(SignatureError::Refused(Refused::KeyId)) => {
                return Ok(refused(format!(
                    "the key id {key} holds a quote or another character no Signature header can carry; name the actor without one"
                )));
            }
            Err(error) => return Ok(refused(error.to_string())),
        };
        let request = lunarlight_http::Request::new(Method::Post, SecretText::plain(inbox))
            .at_most(ANSWER)
            .identified(USER_AGENT);
        let request = carried.into_iter().fold(request, |request, (name, value)| {
            request.header(name, SecretText::plain(value))
        });
        let request = request
            .header("Signature", SecretText::plain(signature))
            .body(body);
        Ok(answered(&http.answer(request).await?, self.waits))
    }

    /// The `Signature` header of a delivery to `inbox` with `headers`, by
    /// this actor's key, named `key`.
    async fn signed<G: Signer + ?Sized>(
        &self,
        signer: &G,
        key: &str,
        inbox: &str,
        headers: &Headers,
    ) -> Result<String, SignatureError> {
        let algorithm = Algorithm::RsaPkcs1Sha256;
        let held = Key::read(algorithm, &self.key).map_err(CryptoError::from)?;
        Input::new(key, SIGNED)
            .with_algorithm(AlgorithmName::RsaSha256)
            .sign(
                &signer,
                algorithm,
                held.signing(),
                &cavage::Request {
                    method: Method::Post.as_str(),
                    target: inbox,
                    headers,
                },
            )
            .await
    }
}

/// The host an inbox's signature names, where the inbox is an https URL.
fn addressed(inbox: &str) -> Option<String> {
    let address = Address::parse(inbox).filter(|address| address.scheme() == "https")?;
    Some(address.authority())
}

/// What an inbox's answer means. An inbox that is gone for good counts as
/// delivered, as nothing will ever take it there.
fn answered(response: &Response, waits: Waits) -> Sent {
    if response.status == status::GONE {
        return Sent::Landed(Facts::default());
    }
    response
        .failure(waits, None, "the inbox", String::new)
        .unwrap_or_else(|| Sent::Landed(Facts::default()))
}

/// What herald's ActivityPub actor can do: one Note per announcement,
/// delivered to its followers, and nothing it can read back, pin or edit.
#[must_use]
pub fn actor_profile() -> Profile {
    Profile {
        markup: ACTOR_MARKUP,
        measure: Measure::Chars,
        limits: Limits {
            title: TITLE,
            text: TEXT,
            followup: TEXT,
            thread_name: TITLE,
        },
        features: Features {
            threads: Threads::None,
            crosspost: false,
            pins: Pins::None,
            reads_back: false,
            edits: true,
            mentions: MentionStyle::None,
            people: false,
            interactions: false,
        },
        symbols: herald_core::Symbols::DEFAULT,
    }
}
