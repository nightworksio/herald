//! An event published to a route's feed of herald's own (ADR-0046): as an
//! envelope proved by the instance's newest key, listed first in the feed
//! the store keeps, once for each revision the route shows.

use herald_core::{
    Entry, Event, Facts, Feed, FeedItem, Identity, Key, Revise, Revision, Step, Visibility, revise,
};
use herald_keys::ed25519_of;
use herald_kinds::Fed;
use herald_peers::discovery::Instance;
use herald_peers::feed::{Envelope, identity, shows, withdrawn};
use herald_peers::keys::Key as PublicKey;
use herald_peers::keys::method;
use herald_peers::proof::{proved, unproved};
use herald_ports::{Ledger, Published, Store, Versioned, Written, public_half, signature};
use lunarlight_crypto::{Algorithm, Signer};
use lunarlight_json::{Integers, canonical};
use lunarlight_secret::Secret;

use super::{Outcome, Run, Stop, stopped, stored};

/// Why an event that is not public enters no feed.
pub(crate) const PRIVATE: &str =
    "the event is not public, and a herald feed is served to anyone, so it enters none";

impl<S: Store, C: lunarlight_clock::Clock, G: Signer, H> Run<'_, S, C, G, H> {
    /// What the route did with `event`, published to its feed `fed`: where
    /// the routing saw it as anything but public, its envelope withdrawn
    /// from the feed where the feed lists one; left out where the route
    /// shows it already; and otherwise entered first in the feed and landed
    /// as the route's post.
    pub(crate) async fn fed(&self, fed: Fed<'_>, event: &Event) -> Outcome {
        let key = Key::derive(&self.route.config.route.id, event.identity());
        let entry = match self.ports.store.ledger().entry(&key).await {
            Ok(entry) => entry,
            Err(error) => return stopped(stored(error)),
        };
        if self.seen != Visibility::Public {
            return self.withheld(fed, event, entry).await;
        }
        let instance = self.route.instance();
        let envelope = match instance.envelope(
            (event, Visibility::Public),
            self.kinds.get(event.kind()),
            fed.feeding.envelope,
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
        let shown =
            |item: Option<&FeedItem>| item.is_some_and(|item| shows(&item.envelope, &envelope));
        let entered = match self.entered(fed, &instance, &envelope, shown).await {
            Ok(entered) => entered.unwrap_or_default(),
            Err(reason) => return stopped(reason),
        };
        let landed = self
            .fed_entry(key, entry.as_ref())
            .through(event.source())
            .revising(revision)
            .landed(
                Step::Post,
                Facts {
                    message: Some(entered.to_string()),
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
    /// but public: its envelope withdrawn by a tombstone where the feed
    /// lists one, and the route's post forgotten, so the event enters again
    /// once it is public; left out in any case.
    async fn withheld(
        &self,
        fed: Fed<'_>,
        event: &Event,
        entry: Option<Versioned<Entry>>,
    ) -> Outcome {
        let skipped = Outcome::Skipped(PRIVATE.to_owned());
        match self.tombstoned(fed, event.identity()).await {
            Err(reason) => stopped(reason),
            Ok(false) => skipped,
            Ok(true) => {
                let key = Key::derive(&self.route.config.route.id, event.identity());
                let forgotten = self.fed_entry(key, None);
                self.recorded(&forgotten, entry, skipped).await
            }
        }
    }

    /// What the route did with `identity`, a release the forge deleted
    /// whose post `record` keeps (ADR-0048): its envelope withdrawn by a
    /// tombstone, and its post forgotten, so a re-created release enters
    /// again.
    pub(super) async fn unfed(
        &self,
        fed: Fed<'_>,
        identity: &Identity,
        record: Versioned<Entry>,
    ) -> Outcome {
        if let Err(reason) = self.tombstoned(fed, identity).await {
            return stopped(reason);
        }
        let forgotten = self.fed_entry(record.value.key, None);
        let withdrawn = Outcome::Sent {
            steps: vec![Step::Delete(0)],
        };
        self.recorded(&forgotten, Some(record), withdrawn).await
    }

    /// Whether the feed listed the envelope of `identity`, which a
    /// tombstone replaces now; false where it lists none, or one withdrawn.
    async fn tombstoned(&self, fed: Fed<'_>, identity: &Identity) -> Result<bool, Stop> {
        let identity = identity.as_str();
        let destination = &self.route.config.route.destination;
        let gone = |item: Option<&FeedItem>| item.is_none_or(|item| withdrawn(&item.envelope));
        let listed = self
            .ports
            .store
            .published()
            .feed(destination)
            .await
            .map_err(stored)?;
        if gone(
            listed
                .as_ref()
                .and_then(|listed| listed.value.held(identity)),
        ) {
            return Ok(false);
        }
        let instance = self.route.instance();
        let tombstone = instance.tombstone(identity, self.ports.clock.now());
        self.entered(fed, &instance, &tombstone, gone).await?;
        Ok(true)
    }

    /// What the route did with `event`, whose envelope is `revision`, where
    /// it carries the event already: nothing where `entry` keeps no post of
    /// it and it is an edit, or where it carries this revision; none where
    /// it is to be carried.
    pub(super) fn unrevised(
        &self,
        entry: Option<&Versioned<Entry>>,
        event: &Event,
        revision: &Revision,
    ) -> Option<Outcome> {
        let delivery = &self.route.config.route.delivery;
        let posted = entry
            .map(|entry| &entry.value)
            .filter(|entry| entry.message(&Step::Post).is_some());
        match posted {
            None if event.edited() => Some(Outcome::Unedited),
            Some(shown) if revise(shown, revision, delivery, true) == Revise::Keep => {
                Some(Outcome::AlreadyAnnounced)
            }
            _ => None,
        }
    }

    /// The route's entry for `key`, kept where `entry` keeps it, claimed and
    /// released by this run now: a new one with nothing landed where
    /// `entry` is none.
    pub(super) fn fed_entry(&self, key: Key, entry: Option<&Versioned<Entry>>) -> Entry {
        let now = self.ports.clock.now();
        entry
            .map_or_else(|| Entry::new(key), |entry| entry.value.clone())
            .claimed_by(self.holder, now, now)
            .released()
    }

    /// `outcome`, once `written` is kept over `entry`; what another run's
    /// write first, or the store, made of it otherwise.
    pub(super) async fn recorded(
        &self,
        written: &Entry,
        entry: Option<Versioned<Entry>>,
        outcome: Outcome,
    ) -> Outcome {
        let expected = entry.map(|entry| entry.version);
        match self.ports.store.ledger().put_entry(written, expected).await {
            Ok(Written::Written(_)) => outcome,
            Ok(Written::Conflict) => Outcome::AlreadyAnnounced,
            Err(error) => stopped(stored(error)),
        }
    }

    /// The sequence the route's feed lists `envelope` under, proved and
    /// entered first, where what the feed lists of its event is not yet
    /// `settled`; or what it lists already, where it is. Each write is made
    /// with compare-and-set within the store's attempts.
    async fn entered(
        &self,
        fed: Fed<'_>,
        instance: &Instance<'_>,
        envelope: &Envelope,
        settled: impl Fn(Option<&FeedItem>) -> bool,
    ) -> Result<Option<u64>, Stop> {
        let destination = &self.route.config.route.destination;
        let event = identity(envelope);
        let public = self.public(fed.key).await?;
        let proved = self.proved((fed.key, &public), instance, envelope).await?;
        let published = self.ports.store.published();
        for _ in 0..self.route.attempts {
            let held = published.feed(destination).await.map_err(stored)?;
            let listing = held
                .as_ref()
                .map_or_else(Feed::default, |held| held.value.clone());
            let item = listing.held(event);
            if settled(item) {
                return Ok(item.map(|item| item.sequence));
            }
            let next = listing.entered(proved.clone(), fed.feeding.keep);
            let expected = held.map(|held| held.version);
            match published
                .put_feed(destination, &next, expected)
                .await
                .map_err(stored)?
            {
                Written::Written(_) => return Ok(Some(next.newest)),
                Written::Conflict => {}
            }
        }
        Err(Stop::Store(format!(
            "the feed was written by another run each of {} times herald wrote it",
            self.route.attempts
        )))
    }

    /// The public half of the instance's newest key, `key`.
    pub(super) async fn public(&self, key: &Secret<String>) -> Result<PublicKey, Stop> {
        let spki = public_half(self.ports.signer, Algorithm::Ed25519, key)
            .await
            .map_err(unprovable)?;
        ed25519_of(&spki).ok_or_else(|| {
            Stop::Proof(format!(
                "the federation key {} is not an Ed25519 key",
                key.name().unwrap_or_default()
            ))
        })
    }

    /// `envelope` proved by the instance's newest key, `key`, whose public
    /// half is `public`, as of now.
    pub(super) async fn proved(
        &self,
        (key, public): (&Secret<String>, &PublicKey),
        instance: &Instance<'_>,
        envelope: &Envelope,
    ) -> Result<Envelope, Stop> {
        let ready = unproved(
            envelope,
            &method(instance.domain, public),
            self.ports.clock.now(),
        )
        .map_err(unprovable)?;
        let signature = signature(self.ports.signer, Algorithm::Ed25519, key, ready.message())
            .await
            .map_err(unprovable)?;
        Ok(proved(envelope.clone(), &ready, &signature))
    }
}

/// Why an envelope could not be proved: `error`, as it says.
pub(super) fn unprovable(error: impl std::fmt::Display) -> Stop {
    Stop::Proof(error.to_string())
}
