use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use herald_core::RecordKind;
use herald_ports::StoreError;
use herald_records::{Blob, RecordBackend, RecordStore, Wrote};
use lunarlight_ci::results::{RESULTS_URL, RUNTIME_TOKEN, Results, ResultsKind};
use lunarlight_crypto::{decode_base64, encode_base64};
use lunarlight_http::Http;
use lunarlight_secret::Secret;
use serde::{Deserialize, Serialize};

/// The prefix of every generation's key where none is given.
const PREFIX: &str = "herald-state";

/// What connects to the origin a signed blob URL names.
pub type Blobs<'a, H> = Box<dyn Fn(&str) -> Result<H, String> + Send + Sync + 'a>;

/// Where the records are kept: the Actions cache of the run, reached at its
/// results service with its runtime token.
#[derive(Debug, Clone)]
pub struct ActionsCache {
    pub(crate) results: Results,
    pub(crate) prefix: String,
    keeps: Vec<RecordKind>,
    refused: Option<String>,
}

impl ActionsCache {
    /// The cache of the results service at the origin of `results`, reached
    /// with the run's runtime `token`, its generations keyed by `prefix` or
    /// `herald-state`.
    ///
    /// # Errors
    ///
    /// Where the token may not be sent to `results`, or no header carries
    /// it, quoting neither.
    pub fn new(results: &str, token: Secret<String>, prefix: Option<&str>) -> Result<Self, String> {
        let results = Results::new(results, token).map_err(|error| match error.reason() {
            ResultsKind::BadToken => format!(
                "{RUNTIME_TOKEN} is empty, or holds a character a header cannot carry as it is written"
            ),
            _ => format!(
                "{RESULTS_URL} is not an address the run's token is sent to: an https one, or an http one on localhost, 127.0.0.1 or [::1], with its scheme in lowercase and no user or fragment"
            ),
        })?;
        Ok(Self {
            results,
            prefix: prefix.unwrap_or(PREFIX).to_owned(),
            keeps: Vec::new(),
            refused: None,
        })
    }

    /// The cache, taking none of the run's writes where `refused` says
    /// why: its generations are read, and none is saved.
    #[must_use]
    pub fn refusing(mut self, refused: Option<String>) -> Self {
        self.refused = refused;
        self
    }

    /// The cache, keeping besides its ledger, cursors, schedules and
    /// deliveries the kinds `keeps` names.
    #[must_use]
    pub fn keeping(mut self, keeps: &[RecordKind]) -> Self {
        self.keeps = keeps.to_vec();
        self
    }

    /// The store kept in the cache, reaching the results service through
    /// `service` and each signed blob URL's origin through what `blobs`
    /// connects.
    #[must_use]
    pub fn store<H: Http + Send>(
        self,
        service: H,
        blobs: Blobs<'_, H>,
    ) -> ActionsCacheStore<'_, H> {
        let keeps = self.keeps.clone();
        RecordStore::new(CacheRecords {
            cache: self,
            service,
            blobs,
            current: Mutex::new(None),
        })
        .keeping(|kind| keeps.contains(&kind))
    }
}

/// One record in a generation: the generation that wrote it, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Held {
    pub(crate) written: u64,
    pub(crate) bytes: String,
}

/// One generation of the document holding every record.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct Generation {
    pub(crate) number: u64,
    pub(crate) records: BTreeMap<String, Held>,
}

/// An [`ActionsCache`] reached through `Http`: where an
/// [`ActionsCacheStore`] keeps its records.
pub struct CacheRecords<'a, H> {
    pub(crate) cache: ActionsCache,
    pub(crate) service: H,
    pub(crate) blobs: Blobs<'a, H>,
    current: Mutex<Option<Generation>>,
}

impl<H> std::fmt::Debug for CacheRecords<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheRecords")
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

/// The store an [`ActionsCache`] keeps.
pub type ActionsCacheStore<'a, H> = RecordStore<CacheRecords<'a, H>>;

impl<H: Http + Send> CacheRecords<'_, H> {
    fn remembered(&self) -> Option<Generation> {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn remember(&self, generation: Option<Generation>) {
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = generation;
    }

    async fn generation(&self) -> Result<Generation, StoreError> {
        if let Some(generation) = self.remembered() {
            return Ok(generation);
        }
        let generation = self.latest().await?.unwrap_or_default();
        self.remember(Some(generation.clone()));
        Ok(generation)
    }

    async fn written(&self, next: Generation) -> Result<Wrote, StoreError> {
        let wrote = self.publish(&next).await?;
        self.remember((wrote == Wrote::Written).then_some(next));
        Ok(wrote)
    }

    fn conflict(&self) -> Wrote {
        self.remember(None);
        Wrote::Conflict
    }

    /// Why the run saves no generation, where it saves none.
    fn saving(&self) -> Result<(), StoreError> {
        match &self.cache.refused {
            Some(why) => Err(StoreError::refused(why)),
            None => Ok(()),
        }
    }
}

impl<H: Http + Send> RecordBackend for CacheRecords<'_, H> {
    fn one_at_a_time(&self) -> bool {
        true
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        let generation = self.generation().await?;
        let Some(held) = generation.records.get(path) else {
            return Ok(None);
        };
        let bytes = decode_base64(&held.bytes)
            .ok_or_else(|| StoreError::unreadable(path, "it is not base64"))?;
        Ok(Some(Blob {
            token: held.written.to_string(),
            bytes,
        }))
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let inside = format!("{directory}/");
        Ok(self
            .generation()
            .await?
            .records
            .into_keys()
            .filter(|path| path.starts_with(&inside))
            .collect())
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        self.saving()?;
        let mut next = self.generation().await?;
        let current = next.records.get(path).map(|held| held.written.to_string());
        if current.as_deref() != replacing {
            return Ok(self.conflict());
        }
        next.number += 1;
        next.records.insert(
            path.to_owned(),
            Held {
                written: next.number,
                bytes: encode_base64(bytes),
            },
        );
        self.written(next).await
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        self.saving()?;
        let mut next = self.generation().await?;
        let Some(held) = next.records.remove(path) else {
            return Ok(Wrote::Written);
        };
        if held.written.to_string() != replacing {
            return Ok(self.conflict());
        }
        next.number += 1;
        self.written(next).await
    }
}
