//! A record at its place: read, written, removed and listed under each name
//! it may be kept by (ADR-0159).

use std::collections::BTreeSet;
use std::sync::PoisonError;

use herald_ports::{StoreError, Version, Versioned, Written};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::RecordStore;
use crate::place::Place;
use crate::records::{Blob, RecordBackend, Wrote};

/// A record as it is kept: its version beside it, and, where it replaced
/// one at its earlier path, the digest of that one's token.
#[derive(Serialize, Deserialize)]
struct Stored {
    version: u64,
    record: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replaced: Option<String>,
}

/// A record read at one path, with what replacing it must name.
struct Read {
    path: String,
    token: String,
    stored: Stored,
}

/// What a place holds, over each path it may be kept at.
#[derive(Default)]
struct Found {
    /// The record it holds, as last written at either path.
    last: Option<Read>,
    /// The token of the one at the path it is written at.
    token: Option<String>,
    /// The token of the one at the earlier path.
    earlier: Option<String>,
    /// The digest of the token of the one last replaced at the earlier path.
    replaced: Option<String>,
}

impl Found {
    /// What a place holds `written` at the path it is written at and
    /// `earlier` at the earlier one. The one at the earlier path is the last
    /// written, unless it is the one `written` replaced and did not get to
    /// remove: only an earlier herald writes there. That herald reads
    /// nothing at the other path and counts its versions from the first
    /// again, so they are counted on from the version of `written`: who read
    /// that one does not write over this one.
    fn of(written: Option<Read>, earlier: Option<Read>) -> Self {
        let tokens = [&written, &earlier].map(|read| read.as_ref().map(|read| read.token.clone()));
        let [token, beside] = tokens;
        let replaced = written
            .as_ref()
            .and_then(|read| read.stored.replaced.clone());
        let replacing = beside.as_deref().map(herald_core::digest);
        let last = if replacing.is_some() && replacing != replaced {
            let before = written.map_or(0, |read| read.stored.version);
            earlier.map(|mut read| {
                read.stored.version += before;
                read
            })
        } else {
            written
        };
        Self {
            last,
            token,
            earlier: beside,
            replaced: replacing.or(replaced),
        }
    }

    /// The version of the record, where there is one.
    fn version(&self) -> Option<Version> {
        self.last.as_ref().map(|read| Version(read.stored.version))
    }
}

/// Why a record could not be read, and the path it could not be read at.
struct Unread {
    path: String,
    error: StoreError,
}

impl From<Unread> for StoreError {
    fn from(unread: Unread) -> Self {
        unread.error
    }
}

fn encoded(place: &Place, value: &impl Serialize) -> Result<Value, StoreError> {
    serde_json::to_value(value).map_err(|error| StoreError::unreadable(place.path(), error))
}

fn changing(path: &str, doing: &str) -> StoreError {
    StoreError::unavailable(format_args!("{path} kept changing while herald {doing} it"))
}

impl<R: RecordBackend> RecordStore<R> {
    /// What the backend holds at `path`, one of the paths of `place`.
    async fn blob(&self, place: &Place, path: &str) -> Result<Option<Blob>, StoreError> {
        if place.earlier() == Some(path) {
            self.records.read_earlier(path).await
        } else {
            self.records.read(path).await
        }
    }

    /// The record at `path`, one of the paths of `place`, opened as sealed
    /// there.
    async fn read(&self, place: &Place, path: &str) -> Result<Option<Read>, StoreError> {
        let Some(Blob { token, bytes }) = self.blob(place, path).await? else {
            return Ok(None);
        };
        let bytes = match &self.seal {
            Some(seal) => seal.opened(path, &bytes)?,
            None => bytes,
        };
        let stored =
            serde_json::from_slice(&bytes).map_err(|error| StoreError::unreadable(path, error))?;
        Ok(Some(Read {
            path: path.to_owned(),
            token,
            stored,
        }))
    }

    async fn read_at(&self, place: &Place, path: &str) -> Result<Option<Read>, Unread> {
        self.read(place, path).await.map_err(|error| Unread {
            path: path.to_owned(),
            error,
        })
    }

    /// What `place` holds. Its earlier path is read first, so that a record
    /// another run moves meanwhile is found at one of the two.
    async fn found(&self, place: &Place) -> Result<Found, Unread> {
        let earlier = match place.earlier() {
            Some(path) => self.read_at(place, path).await?,
            None => None,
        };
        let written = self.read_at(place, place.path()).await?;
        Ok(Found::of(written, earlier))
    }

    async fn held<T: DeserializeOwned>(
        &self,
        place: &Place,
    ) -> Result<Option<Versioned<T>>, Unread> {
        let found = self.found(place).await?;
        let Some(Read { path, stored, .. }) = found.last else {
            return Ok(None);
        };
        match serde_json::from_value(stored.record) {
            Ok(value) => Ok(Some(Versioned {
                value,
                version: Version(stored.version),
            })),
            Err(error) => Err(Unread {
                error: StoreError::unreadable(&path, error),
                path,
            }),
        }
    }

    /// The record `place` holds.
    pub(super) async fn record<T: DeserializeOwned>(
        &self,
        place: &Place,
    ) -> Result<Option<Versioned<T>>, StoreError> {
        Ok(self.held(place).await?)
    }

    /// The record `place` holds as a listing reads it: one that cannot be
    /// read is skipped, and its path kept to report.
    pub(super) async fn listed<T: DeserializeOwned>(
        &self,
        place: &Place,
    ) -> Result<Option<Versioned<T>>, StoreError> {
        match self.held(place).await {
            Err(Unread {
                path,
                error: StoreError::Corrupt { .. },
            }) => {
                self.skipped
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(path);
                Ok(None)
            }
            held => Ok(held?),
        }
    }

    /// `record` written at `version` in place of what `found` says `place`
    /// holds, and the one at its earlier path removed. Where that removal
    /// loses a race or fails, what is left there is either told apart as the
    /// one replaced, or an earlier herald's later write.
    async fn write(
        &self,
        place: &Place,
        (version, record): (Version, &Value),
        found: &Found,
    ) -> Result<Wrote, StoreError> {
        let path = place.path();
        let stored = Stored {
            version: version.0,
            record: record.clone(),
            replaced: found.replaced.clone(),
        };
        let bytes = encoded(place, &stored)?.to_string().into_bytes();
        let bytes = match &self.seal {
            Some(seal) => seal.sealed(path, &bytes),
            None => bytes,
        };
        let wrote = self
            .settled_write(path, &bytes, found.token.as_deref())
            .await?;
        if let (Wrote::Written, Some(path), Some(token)) =
            (wrote, place.earlier(), found.earlier.as_deref())
        {
            self.records.remove(path, token).await.ok();
        }
        Ok(wrote)
    }

    /// `value` written at `place` where the record there is at `expected`.
    pub(super) async fn compare_and_set<T: Serialize>(
        &self,
        place: &Place,
        value: &T,
        expected: Option<Version>,
    ) -> Result<Written, StoreError> {
        let record = encoded(place, value)?;
        for _ in 0..self.attempts.get() {
            let found = self.found(place).await?;
            if found.version() != expected {
                return Ok(Written::Conflict);
            }
            let version = Version(expected.map_or(1, |Version(number)| number + 1));
            if self.write(place, (version, &record), &found).await? == Wrote::Written {
                return Ok(Written::Written(version));
            }
        }
        Ok(Written::Conflict)
    }

    /// `value` written at `place`, whatever is there.
    pub(super) async fn kept<T: Serialize>(
        &self,
        place: &Place,
        value: &T,
    ) -> Result<(), StoreError> {
        let record = encoded(place, value)?;
        for _ in 0..self.attempts.get() {
            let found = self.found(place).await?;
            let version = found.version().unwrap_or(Version(1));
            if self.write(place, (version, &record), &found).await? == Wrote::Written {
                return Ok(());
            }
        }
        Err(changing(place.path(), "wrote"))
    }

    /// `value` written at `place` where nothing is there.
    pub(super) async fn added<T: Serialize>(
        &self,
        place: &Place,
        value: &T,
    ) -> Result<(), StoreError> {
        for path in place.paths() {
            if self.blob(place, path).await?.is_some() {
                return Ok(());
            }
        }
        let record = encoded(place, value)?;
        self.write(place, (Version(1), &record), &Found::default())
            .await
            .map(|_| ())
    }

    /// What `place` holds removed from each of its paths, the earlier one
    /// first: a removal that stops between them leaves the record, and not
    /// one it replaced.
    pub(super) async fn removed(&self, place: &Place) -> Result<(), StoreError> {
        for path in place.paths() {
            self.removed_at(place, path).await?;
        }
        Ok(())
    }

    async fn removed_at(&self, place: &Place, path: &str) -> Result<(), StoreError> {
        for _ in 0..self.attempts.get() {
            let Some(Blob { token, .. }) = self.blob(place, path).await? else {
                return Ok(());
            };
            if self.settled_removal(path, &token).await? == Wrote::Written {
                return Ok(());
            }
        }
        Err(changing(path, "removed"))
    }

    /// The place of every record in `directory`, one held at both of its
    /// paths once.
    pub(super) async fn places(&self, directory: &Place) -> Result<Vec<Place>, StoreError> {
        let mut listed = match directory.earlier() {
            Some(path) => self.records.list_earlier(path).await?,
            None => Vec::new(),
        };
        listed.extend(self.records.list(directory.path()).await?);
        let mut places: Vec<Place> = listed.into_iter().map(Place::record).collect();
        let moving: BTreeSet<String> = places
            .iter()
            .filter(|place| place.earlier().is_some())
            .map(|place| place.path().to_owned())
            .collect();
        places.retain(|place| place.earlier().is_some() || !moving.contains(place.path()));
        Ok(places)
    }

    /// Every record in `directory` that can be read.
    pub(super) async fn all<T: DeserializeOwned>(
        &self,
        directory: &Place,
    ) -> Result<Vec<T>, StoreError> {
        let mut found = Vec::new();
        for place in self.places(directory).await? {
            if let Some(record) = self.listed::<T>(&place).await? {
                found.push(record.value);
            }
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
