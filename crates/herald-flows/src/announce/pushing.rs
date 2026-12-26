//! An event pushed to a peer's herald source (ADR-0054): as an envelope
//! proved by the instance's newest key, in a request that key signs, or
//! as it is with a CI run's ID token for the peer to prove (ADR-0064),
//! once for each revision the route shows.

use herald_core::media::JSON;
use herald_core::{
    Audited, Entry, Event, Facts, IdToken, Identity, Key, Revision, Sent, Step, Visibility,
};
use herald_kinds::{IdTokens, Presented, Proving, Pushed};
use herald_peers::answer::CONTENT_TYPE;
use herald_peers::discovery::Instance;
use herald_peers::feed::{Envelope, identity};
use herald_peers::keys::method;
use herald_peers::message::{Covered, Message};
use herald_peers::request::demanded;
use herald_ports::{
    Answered as _, Answering as _, Asking as _, Ledger, Store, Versioned, signature,
};
use jiff::Timestamp;
use lunarlight_ci::{Ask, Asking, IdTokenKind};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Algorithm, Signer};
use lunarlight_http::{Http, Method, Request};
use lunarlight_json::{Integers, canonical};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_signature::digest::{CONTENT_DIGEST, Hash};

use super::feeding::unprovable;
use super::{Outcome, Run, Stop, stopped, stored};

/// Why an event that is not public is pushed to no peer that takes no
/// private events.
pub(crate) const UNSHARED: &str =
    "the event is not public, and the peer takes no private events, so it is pushed none";

/// Who answers a push.
const INBOX: &str = "the peer's inbox";

/// What a token asked of the CI is named, in place of a secret's name.
pub(crate) const ASKED: &str = "the run's ID token";

impl<S: Store, C: Clock, G: Signer, H: Http> Run<'_, S, C, G, H> {
    /// What the route did with `event`, pushed to the peer `pushed` names:
    /// where the routing saw it as anything but public and the peer takes
    /// no private events, withdrawn from the peer where it was pushed;
    /// left out where the route pushed it already; and otherwise pushed,
    /// seen by those the routing saw it seen by, and landed as the route's
    /// post.
    pub(crate) async fn pushed(&self, pushed: Pushed<'_>, event: &Event) -> Outcome {
        let key = Key::derive(&self.route.config.route.id, event.identity());
        let entry = match self.ports.store.ledger().entry(&key).await {
            Ok(entry) => entry,
            Err(error) => return stopped(stored(error)),
        };
        if self.seen != Visibility::Public && !pushed.private {
            return self.unshared(pushed, event, entry).await;
        }
        let instance = self.route.instance();
        let envelope = match instance.envelope(
            (event, self.seen),
            self.kinds.get(event.kind()),
            pushed.envelope,
        ) {
            Ok(envelope) => envelope,
            Err(why) => return stopped(Stop::Refused(why.to_string())),
        };
        let revision = Revision::rendered(
            event,
            [canonical(&envelope, Integers::Exact)
                .unwrap_or_default()
                .as_str()],
        );
        if let Some(unrevised) = self.unrevised(entry.as_ref(), event, &revision) {
            return unrevised;
        }
        if let Err(reason) = self
            .delivered_to(pushed, (&instance, &key), &envelope)
            .await
        {
            return stopped(reason);
        }
        let landed = self
            .fed_entry(key, entry.as_ref())
            .through(event.source())
            .revising(revision)
            .landed(
                Step::Post,
                Facts {
                    message: Some(identity(&envelope).to_owned()),
                    ..Facts::default()
                },
            );
        self.recorded(
            &landed,
            entry,
            Outcome::Sent {
                steps: vec![Step::Post],
            },
        )
        .await
    }

    /// What the route did with `event`, which the routing saw as anything
    /// but public and the peer `pushed` names takes no private events: a
    /// tombstone pushed where the route pushed it, and the route's post
    /// forgotten, so the event is pushed again once it is public; left out
    /// in any case.
    async fn unshared(
        &self,
        pushed: Pushed<'_>,
        event: &Event,
        entry: Option<Versioned<Entry>>,
    ) -> Outcome {
        let skipped = Outcome::Skipped(UNSHARED.to_owned());
        let Some(record) = entry.filter(|entry| entry.value.message(&Step::Post).is_some()) else {
            return skipped;
        };
        match self.unpushed(pushed, event.identity(), record).await {
            Outcome::Sent { .. } => skipped,
            outcome => outcome,
        }
    }

    /// What the route did with `identity`, which it pushed and whose post
    /// `record` keeps: a tombstone of it pushed to the peer `pushed` names,
    /// and its post forgotten, so a re-created release is pushed again.
    pub(super) async fn unpushed(
        &self,
        pushed: Pushed<'_>,
        identity: &Identity,
        record: Versioned<Entry>,
    ) -> Outcome {
        let instance = self.route.instance();
        let tombstone = instance.tombstone(identity.as_str(), self.ports.clock.now());
        let key = record.value.key;
        if let Err(reason) = self
            .delivered_to(pushed, (&instance, &key), &tombstone)
            .await
        {
            return stopped(reason);
        }
        let forgotten = self.fed_entry(key, None);
        let withdrawn = Outcome::Sent {
            steps: vec![Step::Delete(0)],
        };
        self.recorded(&forgotten, Some(record), withdrawn).await
    }

    /// `envelope` of the announcement `key` keys, pushed to the peer
    /// `pushed` names: proved by the instance's newest key in a request
    /// that key signs, under a nonce no other request takes; or as it is,
    /// with the run's ID token, for the peer to prove (ADR-0064). Done once
    /// the peer's inbox took it.
    async fn delivered_to(
        &self,
        pushed: Pushed<'_>,
        (instance, key): (&Instance<'_>, &Key),
        envelope: &Envelope,
    ) -> Result<(), Stop> {
        let mut spent = None;
        let (body, request) = match pushed.proving {
            Proving::Key(secret) => {
                self.signed((pushed.inbox, secret), (instance, key), envelope)
                    .await?
            }
            Proving::IdToken { tokens, audience } => {
                let (token, read) = self.id_token(tokens, audience).await?;
                if !meant_for(&token, audience) {
                    return Err(unmeant(audience));
                }
                let body = envelope.to_string().into_bytes();
                let request = Request::new(Method::Post, SecretText::plain(pushed.inbox))
                    .header(CONTENT_TYPE, SecretText::plain(JSON))
                    .bearing(token.clone());
                spent = read.map(|read| (read, token));
                (body, request)
            }
        };
        let response = self
            .http
            .answer(Request {
                body,
                most: Some(Audited::NAMED_MOST),
                ..request
            })
            .await
            .map_err(|error| {
                if let Some((read, token)) = spent.filter(|_| error.unsent()) {
                    read.unspent(&token);
                }
                Stop::Unreachable(error.to_string())
            })?;
        let said = || Audited::named(&String::from_utf8_lossy(response.whole()));
        match response.failure(pushed.waits, None, INBOX, said) {
            None | Some(Sent::Landed(_)) => Ok(()),
            Some(Sent::RetryAfter(after)) => Err(Stop::RetryAfter(after)),
            Some(Sent::Refused(reason)) => Err(Stop::Refused(reason)),
        }
    }

    /// The run's ID token for one push, meant for `audience`: asked of the
    /// CI afresh, or the first of those read from its variables no push
    /// presented that is meant for it, with what holds them presented; a
    /// token meant for another stays unpresented for the destination it is
    /// meant for.
    ///
    /// # Errors
    ///
    /// The CI's address is neither `https` nor `http` to this machine, the
    /// CI does not answer one, every one read was presented, or none left
    /// is meant for `audience`.
    async fn id_token<'t>(
        &self,
        tokens: IdTokens<'t>,
        audience: &str,
    ) -> Result<(Secret<String>, Option<&'t Presented>), Stop> {
        let (url, token) = match tokens {
            IdTokens::Requested { url, token } => (url, token),
            IdTokens::Read { tokens, presented } => {
                return match presented.next(tokens, |token| meant_for(token, audience)) {
                    Some(token) => Ok((token, Some(presented))),
                    None if presented.spent(tokens) => Err(Stop::Limit(
                        "every ID token the run read was presented once; a later run pushes the rest, or give the run one more in id_tokens for each push".to_owned(),
                    )),
                    None => Err(unmeant(audience)),
                };
            }
        };
        let asking = Asking::github(url, token.clone(), &Ask::new().audience(audience))
            .map_err(|error| match error.reason() {
                IdTokenKind::Address => Stop::Refused(format!(
                    "{} is neither https nor http to this machine, so the run's ID token is not asked of it",
                    url.name().unwrap_or_default()
                )),
                _ => Stop::Refused(format!(
                    "{} holds a character no header carries as it is, so the run's ID token is not asked with it",
                    token.name().unwrap_or_default()
                )),
            })?;
        let response = self
            .http
            .answer(asking.request())
            .await
            .map_err(|error| Stop::Unreachable(format!("the run's ID token: {error}")))?;
        asking
            .read(&response)
            .map(|token| (token, None))
            .map_err(|error| match error.reason() {
                IdTokenKind::Refused => Stop::Refused(format!(
                    "the CI answered {} when asked for the run's ID token",
                    response.status
                )),
                IdTokenKind::Audience => unmeant(audience),
                _ => Stop::Refused("the CI answered no ID token when asked for one".to_owned()),
            })
    }

    /// `envelope` of the announcement `key` keys, proved by the instance's
    /// newest key, `secret`, and the request to `inbox` carrying it, which
    /// that key signs under a nonce no other request takes.
    async fn signed(
        &self,
        (inbox, secret): (&str, &Secret<String>),
        (instance, key): (&Instance<'_>, &Key),
        envelope: &Envelope,
    ) -> Result<(Vec<u8>, Request), Stop> {
        let public = self.public(secret).await?;
        let proved = self.proved((secret, &public), instance, envelope).await?;
        let body = proved.to_string().into_bytes();
        let now = self.ports.clock.now();
        let mut fields = vec![
            (CONTENT_TYPE.to_owned(), JSON.to_owned()),
            (CONTENT_DIGEST.to_owned(), Hash::Sha256.field(&body)),
        ];
        let covered = Covered {
            components: demanded().to_vec(),
            created: now,
            expires: now
                .saturating_add(self.route.signed_for)
                .unwrap_or(Timestamp::MAX),
            nonce: Some(
                key.revised(&format!("{}.{}", self.holder, now.as_nanosecond()))
                    .to_string(),
            ),
            keyid: method(instance.domain, &public),
        };
        let message = Message {
            method: "POST",
            url: inbox,
            status: None,
            fields: &fields,
        };
        let base = covered.base(&message).map_err(unprovable)?;
        let signature = signature(self.ports.signer, Algorithm::Ed25519, secret, &base)
            .await
            .map_err(unprovable)?;
        fields.extend(covered.fields(&signature).map_err(unprovable)?);
        let request = fields.into_iter().fold(
            Request::new(Method::Post, SecretText::plain(inbox)),
            |request, (name, value)| request.header(name, SecretText::plain(&value)),
        );
        Ok((body, request))
    }
}

/// Whether `token` is an ID token meant for `audience`.
fn meant_for(token: &Secret<String>, audience: &str) -> bool {
    IdToken::read(token.expose()).is_ok_and(|read| read.meant_for(audience))
}

/// Why no ID token is presented where none the run holds is meant for
/// `audience`.
fn unmeant(audience: &str) -> Stop {
    Stop::Refused(format!(
        "the run's ID token is not meant for {audience}, so it is not sent"
    ))
}
