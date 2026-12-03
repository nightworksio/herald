//! herald's `Store` kept in any backend, one record per path.

use herald_core::Decided;
use herald_ports::Decisions;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use herald_core::{
    Attempts, AuditDay, Cursor, DestinationName, Entry, Feed, Hold, KeptToken, Key, Latest,
    Listing, Membership, PeerKeys, Pending, Publication, PublishedKeys, RecordKind, RouteId,
    Schedule, SourceName, State, Subscription, Window,
};
use herald_ports::{
    Admitted, Announcements, Cursors, Deliveries, Heard, Held, Inboxes, Keeper, Keyring, KnownKey,
    Ledger, Notes, Outboxed, Pins, Positions, RecordOptions, Schedules, StoreError, Subscriptions,
    Tokens, Version, Versioned, Waiting, Written,
};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::paths;
use crate::records::{Blob, RecordBackend, Wrote};
use crate::seal::Seal;

/// A record as it is kept: its version beside it.
#[derive(Serialize, Deserialize)]
struct Stored {
    version: u64,
    record: Value,
}

/// A key as it is kept.
#[derive(Serialize, Deserialize)]
struct Known {
    owner: String,
    pem: String,
    fetched: Timestamp,
}

/// A Note as it is kept: the actor that published it, the announcement it
/// is of and when, beside it.
#[derive(Serialize, Deserialize)]
struct Published {
    actor: String,
    key: Key,
    note: String,
    at: Timestamp,
}

/// A record read, with what replacing it must name.
struct Read {
    token: String,
    version: Version,
    record: Value,
}

/// The `Store` kept in `R`, one record per path.
#[derive(Debug, Clone)]
pub struct RecordStore<R> {
    records: Tallied<R>,
    skipped: Arc<Mutex<BTreeSet<String>>>,
    keeps: BTreeSet<RecordKind>,
    seal: Option<Seal>,
    attempts: Attempts,
}

/// A backend whose every read, listing, write and removal is heard by the
/// kind of record it is of (ADR-0089).
#[derive(Debug, Clone)]
struct Tallied<R> {
    records: R,
    heard: Heard,
}

impl<R: RecordBackend> RecordBackend for Tallied<R> {
    fn one_at_a_time(&self) -> bool {
        self.records.one_at_a_time()
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        self.heard.read(paths::kind(path));
        self.records.read(path).await
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        self.heard.read(paths::kind(directory));
        self.records.list(directory).await
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        self.heard.wrote(paths::kind(path));
        self.records.write(path, bytes, replacing).await
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        self.heard.wrote(paths::kind(path));
        self.records.remove(path, replacing).await
    }
}

fn opened(seal: Option<&Seal>, path: &str, bytes: Vec<u8>) -> Result<Vec<u8>, StoreError> {
    match seal {
        Some(seal) => seal.opened(path, &bytes),
        None => Ok(bytes),
    }
}

fn sealed(seal: Option<&Seal>, path: &str, bytes: Vec<u8>) -> Vec<u8> {
    match seal {
        Some(seal) => seal.sealed(path, &bytes),
        None => bytes,
    }
}

fn encoded(path: &str, value: &impl Serialize) -> Result<Value, StoreError> {
    serde_json::to_value(value).map_err(|error| StoreError::unreadable(path, error))
}

fn changing(path: &str, doing: &str) -> StoreError {
    StoreError::unavailable(format_args!("{path} kept changing while herald {doing} it"))
}

impl<R: RecordBackend> RecordStore<R> {
    /// The store kept in `records`, keeping every kind of record.
    #[must_use]
    pub fn new(records: R) -> Self {
        Self {
            records: Tallied {
                records,
                heard: Heard::default(),
            },
            skipped: Arc::default(),
            keeps: [
                RecordKind::Subscriptions,
                RecordKind::Pins,
                RecordKind::Notes,
                RecordKind::Latest,
            ]
            .into(),
            seal: None,
            attempts: Attempts::DEFAULT,
        }
    }

    /// The store, keeping its records as `options` says: sealed with its
    /// key where there is one, trying a write that lost a race as many
    /// times as it says, and each read and write heard by what it names.
    #[must_use]
    pub fn with(self, options: RecordOptions) -> Self {
        let mut store = self.sealed(options.seal.map(Seal::new));
        store.attempts = options.attempts;
        store.records.heard = options.heard;
        store
    }

    /// The store, sealing every record it writes with `seal` where there is
    /// one, and reading as corrupt every record that is not sealed with it
    /// (ADR-0005).
    #[must_use]
    pub fn sealed(mut self, seal: impl Into<Option<Seal>>) -> Self {
        self.seal = seal.into();
        self
    }

    /// The store, keeping besides its ledger, cursors, schedules and
    /// deliveries only the kinds `keeps` lets it. Deliveries to followers'
    /// inboxes are kept with subscriptions.
    #[must_use]
    pub fn keeping(mut self, keeps: impl Fn(RecordKind) -> bool) -> Self {
        self.keeps.retain(|kind| keeps(*kind));
        self
    }

    /// The record at `path` as a listing reads it: one that cannot be read
    /// is skipped, and its path kept to report.
    async fn listed<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<Option<Versioned<T>>, StoreError> {
        match self.record::<T>(path).await {
            Err(StoreError::Corrupt { .. }) => {
                self.skipped
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(path.to_owned());
                Ok(None)
            }
            read => read,
        }
    }

    /// The backend it keeps its records in.
    #[must_use]
    pub fn records(&self) -> &R {
        &self.records.records
    }

    async fn read(&self, path: &str) -> Result<Option<Read>, StoreError> {
        let Some(Blob { token, bytes }) = self.records.read(path).await? else {
            return Ok(None);
        };
        let bytes = opened(self.seal.as_ref(), path, bytes)?;
        let stored: Stored =
            serde_json::from_slice(&bytes).map_err(|error| StoreError::unreadable(path, error))?;
        Ok(Some(Read {
            token,
            version: Version(stored.version),
            record: stored.record,
        }))
    }

    async fn write(
        &self,
        path: &str,
        version: Version,
        record: &Value,
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let stored = Stored {
            version: version.0,
            record: record.clone(),
        };
        let bytes = sealed(
            self.seal.as_ref(),
            path,
            encoded(path, &stored)?.to_string().into_bytes(),
        );
        self.records.write(path, &bytes, replacing).await
    }

    async fn record<T: DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<Option<Versioned<T>>, StoreError> {
        let Some(read) = self.read(path).await? else {
            return Ok(None);
        };
        let value = serde_json::from_value(read.record)
            .map_err(|error| StoreError::unreadable(path, error))?;
        Ok(Some(Versioned {
            value,
            version: read.version,
        }))
    }

    async fn compare_and_set<T: Serialize>(
        &self,
        path: &str,
        value: &T,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let record = encoded(path, value)?;
        for _ in 0..self.attempts.get() {
            let read = self.read(path).await?;
            if read.as_ref().map(|read| read.version) != expected {
                return Ok(Written::Conflict);
            }
            let version = Version(expected.map_or(1, |Version(number)| number + 1));
            let token = read.as_ref().map(|read| read.token.as_str());
            if self.write(path, version, &record, token).await? == Wrote::Written {
                return Ok(Written::Written(version));
            }
        }
        Ok(Written::Conflict)
    }

    async fn kept<T: Serialize>(&self, path: &str, value: &T) -> Result<(), StoreError> {
        let record = encoded(path, value)?;
        for _ in 0..self.attempts.get() {
            let read = self.read(path).await?;
            let version = read.as_ref().map_or(Version(1), |read| read.version);
            let token = read.as_ref().map(|read| read.token.as_str());
            if self.write(path, version, &record, token).await? == Wrote::Written {
                return Ok(());
            }
        }
        Err(changing(path, "wrote"))
    }

    async fn added<T: Serialize>(&self, path: &str, value: &T) -> Result<(), StoreError> {
        if self.records.read(path).await?.is_some() {
            return Ok(());
        }
        let record = encoded(path, value)?;
        self.write(path, Version(1), &record, None)
            .await
            .map(|_| ())
    }

    async fn removed(&self, path: &str) -> Result<(), StoreError> {
        for _ in 0..self.attempts.get() {
            let Some(Blob { token, .. }) = self.records.read(path).await? else {
                return Ok(());
            };
            if self.records.remove(path, &token).await? == Wrote::Written {
                return Ok(());
            }
        }
        Err(changing(path, "removed"))
    }

    async fn all<T: DeserializeOwned>(&self, directory: &str) -> Result<Vec<T>, StoreError> {
        let mut found = Vec::new();
        for path in self.records.list(directory).await? {
            if let Some(record) = self.listed::<T>(&path).await? {
                found.push(record.value);
            }
        }
        Ok(found)
    }
}

impl<R: RecordBackend> Inboxes for RecordStore<R> {
    async fn delivery(&self, key: &Key, inbox: &str) -> Result<Option<State>, StoreError> {
        Ok(self
            .record::<State>(&paths::inbox(key, inbox))
            .await?
            .map(|record| record.value))
    }

    async fn put_delivery(&self, key: &Key, inbox: &str, state: &State) -> Result<(), StoreError> {
        self.kept(&paths::inbox(key, inbox), state).await
    }

    async fn forget_deliveries(&self, key: &Key) -> Result<(), StoreError> {
        for path in self.records.list(&paths::inboxes(key)).await? {
            self.removed(&path).await?;
        }
        Ok(())
    }
}

impl<R: RecordBackend> Ledger for RecordStore<R> {
    async fn entry(&self, key: &Key) -> Result<Option<Versioned<Entry>>, StoreError> {
        self.record(&paths::entry(key)).await
    }

    async fn put_entry(
        &self,
        entry: &Entry,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::entry(&entry.key), entry, expected)
            .await
    }

    async fn expire_entries(&self, before: Timestamp) -> Result<Vec<Key>, StoreError> {
        let mut expired = Vec::new();
        for path in self.records.list(paths::LEDGER).await? {
            let listed = self.listed::<Entry>(&path).await?;
            if let Some(entry) = listed.filter(|entry| entry.value.expired(before)) {
                self.removed(&path).await?;
                expired.push(entry.value.key);
            }
        }
        Ok(expired)
    }
}

impl<R: RecordBackend> Cursors for RecordStore<R> {
    async fn cursor(&self, source: &SourceName) -> Result<Option<Versioned<Cursor>>, StoreError> {
        self.record(&paths::cursor(source)).await
    }

    async fn put_cursor(
        &self,
        source: &SourceName,
        cursor: &Cursor,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::cursor(source), cursor, expected)
            .await
    }

    async fn listing(&self, source: &SourceName) -> Result<Option<Versioned<Listing>>, StoreError> {
        self.record(&paths::listing(source)).await
    }

    async fn put_listing(
        &self,
        source: &SourceName,
        listing: &Listing,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::listing(source), listing, expected)
            .await
    }

    async fn members(&self, source: &SourceName) -> Result<Vec<Versioned<Membership>>, StoreError> {
        let mut found = Vec::new();
        for path in self.records.list(&paths::members(source)).await? {
            found.extend(self.listed::<Membership>(&path).await?);
        }
        Ok(found)
    }

    async fn member(
        &self,
        source: &SourceName,
        id: &str,
    ) -> Result<Option<Versioned<Membership>>, StoreError> {
        self.listed(&paths::member(source, id)).await
    }

    async fn put_member(
        &self,
        source: &SourceName,
        membership: &Membership,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let path = paths::member(source, &membership.repository.id);
        self.compare_and_set(&path, membership, expected).await
    }

    async fn forget_member(&self, source: &SourceName, id: &str) -> Result<(), StoreError> {
        self.removed(&paths::member(source, id)).await
    }
}

impl<R: RecordBackend> Schedules for RecordStore<R> {
    async fn every_schedule(&self) -> Result<Vec<Schedule>, StoreError> {
        self.all(paths::SCHEDULES).await
    }

    async fn put_schedules(&self, add: &[Schedule], remove: &[Schedule]) -> Result<(), StoreError> {
        for schedule in remove {
            self.removed(&paths::schedule(schedule)).await?;
        }
        for schedule in add {
            self.added(&paths::schedule(schedule), schedule).await?;
        }
        Ok(())
    }
}

impl<R: RecordBackend> Subscriptions for RecordStore<R> {
    async fn subscribers(
        &self,
        destination: &DestinationName,
        project: &str,
    ) -> Result<Vec<Subscription>, StoreError> {
        self.all(&paths::subscribers(destination, project)).await
    }

    async fn subscribe(&self, subscription: &Subscription) -> Result<(), StoreError> {
        self.kept(&paths::subscribed(subscription), subscription)
            .await
    }

    async fn unsubscribe(&self, subscription: &Subscription) -> Result<(), StoreError> {
        self.removed(&paths::subscribed(subscription)).await
    }
}

impl<R: RecordBackend> Pins for RecordStore<R> {
    async fn pinned(&self, route: &RouteId) -> Result<Option<String>, StoreError> {
        Ok(self
            .record::<String>(&paths::pin(route))
            .await?
            .map(|record| record.value))
    }

    async fn put_pinned(&self, route: &RouteId, post: &str) -> Result<(), StoreError> {
        self.kept(&paths::pin(route), &post).await
    }

    async fn forget_pinned(&self, route: &RouteId, post: &str) -> Result<(), StoreError> {
        if self.pinned(route).await?.as_deref() == Some(post) {
            self.removed(&paths::pin(route)).await?;
        }
        Ok(())
    }
}

impl<R: RecordBackend> Decisions for RecordStore<R> {
    async fn decision(&self, key: &Key) -> Result<Option<Decided>, StoreError> {
        Ok(self
            .record::<Decided>(&paths::decision(key))
            .await?
            .map(|record| record.value))
    }

    async fn put_decision(&self, decided: &Decided) -> Result<(), StoreError> {
        self.kept(&paths::decision(&decided.key), decided).await
    }

    async fn expire_decisions(&self, before: Timestamp) -> Result<(), StoreError> {
        for path in self.records.list(paths::DECISIONS).await? {
            let decided = self.listed::<Decided>(&path).await?;
            if decided.is_some_and(|decided| decided.value.at < before) {
                self.removed(&path).await?;
            }
        }
        Ok(())
    }
}

impl<R: RecordBackend> Positions for RecordStore<R> {
    async fn position(&self, destination: &DestinationName) -> Result<Option<String>, StoreError> {
        Ok(self
            .record::<String>(&paths::position(destination))
            .await?
            .map(|record| record.value))
    }

    async fn put_position(
        &self,
        destination: &DestinationName,
        position: &str,
    ) -> Result<(), StoreError> {
        self.kept(&paths::position(destination), &position).await
    }
}

impl<R: RecordBackend> Waiting for RecordStore<R> {
    async fn pending(&self, hold: &Hold) -> Result<Option<Versioned<Pending>>, StoreError> {
        self.listed(&paths::pending(hold)).await
    }

    async fn every_pending(&self) -> Result<Vec<Versioned<Pending>>, StoreError> {
        let mut found = Vec::new();
        for path in self.records.list(paths::PENDING).await? {
            found.extend(self.listed::<Pending>(&path).await?);
        }
        Ok(found)
    }

    async fn put_pending(
        &self,
        pending: &Pending,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::pending(&pending.hold), pending, expected)
            .await
    }

    async fn drop_pending(&self, hold: &Hold) -> Result<(), StoreError> {
        self.removed(&paths::pending(hold)).await
    }
}

impl<R: RecordBackend> Deliveries for RecordStore<R> {
    async fn admit(
        &self,
        namespace: &'static str,
        id: &str,
        at: Timestamp,
    ) -> Result<Admitted, StoreError> {
        Ok(
            match self
                .compare_and_set(&paths::delivery(namespace, id), &at, None)
                .await?
            {
                Written::Written(_) => Admitted::Fresh,
                Written::Conflict => Admitted::Seen,
            },
        )
    }

    async fn seen(&self, namespace: &'static str, id: &str) -> Result<bool, StoreError> {
        Ok(self
            .record::<Timestamp>(&paths::delivery(namespace, id))
            .await?
            .is_some())
    }

    async fn release(&self, namespace: &'static str, id: &str) -> Result<(), StoreError> {
        self.removed(&paths::delivery(namespace, id)).await
    }

    async fn expire_deliveries(&self, before: Timestamp) -> Result<(), StoreError> {
        for path in self.records.list(paths::DELIVERIES).await? {
            let admitted = self.listed::<Timestamp>(&path).await?;
            if admitted.is_some_and(|admitted| admitted.value < before) {
                self.removed(&path).await?;
            }
        }
        Ok(())
    }
}

impl<R: RecordBackend> Notes for RecordStore<R> {
    async fn note(&self, key: &Key) -> Result<Option<String>, StoreError> {
        Ok(self
            .record::<Published>(&paths::note(key))
            .await?
            .map(|record| record.value.note))
    }

    async fn put_note(
        &self,
        actor: &str,
        key: &Key,
        note: &str,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let path = paths::note(key);
        if let Some(earlier) = self.listed::<Published>(&path).await? {
            let listed = paths::outboxed(&earlier.value.actor, earlier.value.at, key);
            if listed != paths::outboxed(actor, at, key) {
                self.removed(&listed).await?;
            }
        }
        let published = Published {
            actor: actor.to_owned(),
            key: *key,
            note: note.to_owned(),
            at,
        };
        self.kept(&path, &published).await?;
        self.kept(&paths::outboxed(actor, at, key), &key.to_string())
            .await
    }

    async fn outbox(
        &self,
        actor: &str,
        after: Option<&str>,
        most: usize,
    ) -> Result<Outboxed, StoreError> {
        let listed = self
            .records
            .list(&paths::outbox(actor))
            .await?
            .iter()
            .filter_map(|path| paths::outboxed_name(path))
            .filter_map(|name| Outboxed::key(&name).map(|key| (name, key)))
            .collect();
        let keys: Outboxed<Key> = Outboxed::page(listed, after, most);
        let mut notes = Vec::with_capacity(keys.notes.len());
        for key in &keys.notes {
            if let Some(published) = self.listed::<Published>(&paths::note(key)).await? {
                notes.push(published.value.note);
            }
        }
        Ok(Outboxed {
            total: keys.total,
            notes,
            next: keys.next,
        })
    }

    async fn expire_notes(&self, before: Timestamp) -> Result<(), StoreError> {
        for path in self.records.list(paths::NOTES).await? {
            let published = self.listed::<Published>(&path).await?;
            if let Some(published) = published.filter(|published| published.value.at < before) {
                self.unpublished(&published.value).await?;
            }
        }
        Ok(())
    }

    async fn forget_note(&self, key: &Key) -> Result<(), StoreError> {
        match self.listed::<Published>(&paths::note(key)).await? {
            Some(published) => self.unpublished(&published.value).await,
            None => Ok(()),
        }
    }
}

impl<R: RecordBackend> RecordStore<R> {
    /// Forgets the Note `published` was kept as, and its place in its
    /// actor's outbox.
    async fn unpublished(&self, published: &Published) -> Result<(), StoreError> {
        self.removed(&paths::outboxed(
            &published.actor,
            published.at,
            &published.key,
        ))
        .await?;
        self.removed(&paths::note(&published.key)).await
    }
}

impl<R: RecordBackend> Announcements for RecordStore<R> {
    async fn latest(&self, project: &str) -> Result<Option<Versioned<Latest>>, StoreError> {
        self.record(&paths::latest(project)).await
    }

    async fn every_latest(&self) -> Result<Vec<Latest>, StoreError> {
        self.all(paths::LATEST).await
    }

    async fn put_latest(
        &self,
        latest: &Latest,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::latest(&latest.project), latest, expected)
            .await
    }

    async fn forget_latest(&self, project: &str) -> Result<(), StoreError> {
        self.removed(&paths::latest(project)).await
    }
}

impl<R: RecordBackend> Tokens for RecordStore<R> {
    async fn token(&self, name: &str) -> Result<Option<Versioned<KeptToken>>, StoreError> {
        self.listed(&paths::token(name)).await
    }

    async fn put_token(
        &self,
        token: &KeptToken,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::token(&token.name), token, expected)
            .await
    }
}

impl<R: RecordBackend> herald_ports::Published for RecordStore<R> {
    async fn published_keys(&self) -> Result<Option<Versioned<PublishedKeys>>, StoreError> {
        self.listed(paths::PUBLISHED_KEYS).await
    }

    async fn put_published_keys(
        &self,
        keys: &PublishedKeys,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(paths::PUBLISHED_KEYS, keys, expected)
            .await
    }

    async fn publication(&self) -> Result<Option<Versioned<Publication>>, StoreError> {
        self.listed(paths::PUBLICATION).await
    }

    async fn put_publication(
        &self,
        publication: &Publication,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(paths::PUBLICATION, publication, expected)
            .await
    }

    async fn feed(
        &self,
        destination: &DestinationName,
    ) -> Result<Option<Versioned<Feed>>, StoreError> {
        self.listed(&paths::feed(destination)).await
    }

    async fn put_feed(
        &self,
        destination: &DestinationName,
        feed: &Feed,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::feed(destination), feed, expected)
            .await
    }

    async fn peer_keys(&self, peer: &str) -> Result<Option<Versioned<PeerKeys>>, StoreError> {
        self.listed(&paths::peer_keys(peer)).await
    }

    async fn put_peer_keys(
        &self,
        peer: &str,
        keys: &PeerKeys,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::peer_keys(peer), keys, expected)
            .await
    }

    async fn audit(
        &self,
        peer: &str,
        day: &str,
    ) -> Result<Option<Versioned<AuditDay>>, StoreError> {
        self.listed(&paths::audit(peer, day)).await
    }

    async fn put_audit(
        &self,
        audit: &AuditDay,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::audit(&audit.peer, &audit.day), audit, expected)
            .await
    }

    async fn audits(&self, peer: &str) -> Result<Vec<AuditDay>, StoreError> {
        let mut days = Vec::new();
        for path in self.records.list(paths::AUDITS).await? {
            let Some(day) = paths::audit_day(&path) else {
                continue;
            };
            if path == paths::audit(peer, day)
                && let Some(kept) = self.listed::<AuditDay>(&path).await?
            {
                days.push(kept.value);
            }
        }
        Ok(days)
    }

    async fn expire_audits(&self, day: &str) -> Result<(), StoreError> {
        for path in self.records.list(paths::AUDITS).await? {
            if paths::audit_day(&path).is_some_and(|kept| kept < day) {
                self.removed(&path).await?;
            }
        }
        Ok(())
    }

    async fn window(&self, peer: &str) -> Result<Option<Versioned<Window>>, StoreError> {
        self.listed(&paths::window(peer)).await
    }

    async fn put_window(
        &self,
        peer: &str,
        window: &Window,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        self.compare_and_set(&paths::window(peer), window, expected)
            .await
    }
}

/// The kind of record `[store] keeps` names that a record store keeps
/// records of `kind` only for; none where it keeps them always.
#[must_use]
pub fn switched(kind: Held) -> Option<RecordKind> {
    match kind {
        Held::Subscriptions | Held::Inboxes => Some(RecordKind::Subscriptions),
        Held::Pins => Some(RecordKind::Pins),
        Held::Notes => Some(RecordKind::Notes),
        Held::Latest => Some(RecordKind::Latest),
        Held::Ledger
        | Held::Cursors
        | Held::Schedules
        | Held::Deliveries
        | Held::Positions
        | Held::Decisions
        | Held::Pulls
        | Held::Recalls
        | Held::Actions
        | Held::Activity
        | Held::LinkKey
        | Held::Pending
        | Held::Tokens
        | Held::Published => None,
    }
}

impl<R: RecordBackend> Keeper for RecordStore<R> {
    fn holds(&self, kind: Held) -> bool {
        switched(kind).is_none_or(|switch| self.keeps.contains(&switch))
    }

    fn writes_one_at_a_time(&self) -> bool {
        self.records.one_at_a_time()
    }

    fn skipped(&self) -> Vec<String> {
        std::mem::take(&mut *self.skipped.lock().unwrap_or_else(PoisonError::into_inner))
            .into_iter()
            .collect()
    }
}

impl<R: RecordBackend> Keyring for RecordStore<R> {
    async fn known(&self, id: &str) -> Result<Option<KnownKey>, StoreError> {
        Ok(self
            .record::<Known>(&paths::key(id))
            .await?
            .map(|record| KnownKey {
                owner: record.value.owner,
                pem: record.value.pem,
                fetched: record.value.fetched,
            }))
    }

    async fn know(&self, id: &str, key: &KnownKey) -> Result<(), StoreError> {
        let known = Known {
            owner: key.owner.clone(),
            pem: key.pem.clone(),
            fetched: key.fetched,
        };
        self.kept(&paths::key(id), &known).await
    }

    async fn forget_before(&self, before: Timestamp) -> Result<(), StoreError> {
        for path in self.records.list(paths::KEYS).await? {
            let known = self.listed::<Known>(&path).await?;
            if known.is_some_and(|known| known.value.fetched < before) {
                self.removed(&path).await?;
            }
        }
        Ok(())
    }
}

mod actions;
mod activity;
mod link_key;
mod pulls;
mod recalls;

#[cfg(test)]
mod tests {
    use serde::Serializer;
    use serde::ser::Error;

    use super::*;
    use crate::Memory;

    struct Unwritable;

    impl Serialize for Unwritable {
        fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(S::Error::custom("no JSON for this"))
        }
    }

    fn corrupted(reason: &str) -> StoreError {
        StoreError::Corrupt {
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn a_sealed_store_keeps_every_record_and_trusts_none_it_did_not_seal() {
        let seal = || Seal::new(herald_ports::Secret::new("HERALD_STORE_KEY", "k"));
        let sealed = RecordStore::new(Memory::default()).sealed(seal());
        pollster::block_on(async {
            herald_testing::store_conformance(&sealed).await.unwrap();
            herald_testing::keyring_conformance(
                &RecordStore::new(Memory::default()).sealed(seal()),
            )
            .await
            .unwrap();
            let subscription = Subscription {
                destination: DestinationName::new("slack"),
                project: "p".to_owned(),
                subscriber: "u".to_owned(),
                inbox: None,
                pending: None,
            };
            let path = paths::subscribed(&subscription);
            let planted = br#"{"version":1,"record":{"destination":"slack","project":"p","subscriber":"mallory"}}"#;
            assert_eq!(
                sealed.records.write(&path, planted, None).await,
                Ok(Wrote::Written)
            );
            assert_eq!(
                sealed
                    .subscribers(&DestinationName::new("slack"), "p")
                    .await,
                Ok(vec![])
            );
            assert_eq!(sealed.skipped(), std::slice::from_ref(&path));
            assert_eq!(
                sealed.record::<Subscription>(&path).await.err(),
                Some(StoreError::Corrupt {
                    reason: format!("{path} is not sealed by this store's key")
                })
            );
        });
    }

    #[test]
    fn a_value_with_no_json_is_refused_as_corrupt_and_nothing_is_written() {
        let kept = RecordStore::new(Memory::default());
        pollster::block_on(async {
            assert_eq!(
                kept.compare_and_set("a.json", &Unwritable, None)
                    .await
                    .err(),
                Some(corrupted("a.json: no JSON for this"))
            );
            assert_eq!(
                kept.kept("b.json", &Unwritable).await.err(),
                Some(corrupted("b.json: no JSON for this"))
            );
            assert_eq!(
                kept.added("c.json", &Unwritable).await.err(),
                Some(corrupted("c.json: no JSON for this"))
            );
            for path in ["a.json", "b.json", "c.json"] {
                assert!(kept.records.read(path).await.unwrap().is_none());
            }
        });
    }
}
