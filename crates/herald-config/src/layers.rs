//! `[layers.<host>]`: the store a host keeps its records in where it is not
//! `[store]`'s, and the config each such host reads (ADR-0002).

use std::collections::BTreeMap;

use crate::Config;

/// The hosts whose store is not `[store]`'s, and which of them a config is
/// read on.
#[derive(Debug, Clone, Default)]
pub struct Layers {
    /// The host this config is read on, where its store is that host's own.
    pub on: Option<String>,
    /// The config each other such host reads, by the host's name.
    pub each: BTreeMap<String, Config>,
}

impl Layers {
    /// The layers of a config read on the host `host`, where its store is
    /// the host's own, before each other host's config is read.
    pub(crate) fn read_on(host: Option<&str>) -> Self {
        Self {
            on: host.map(str::to_owned),
            each: BTreeMap::new(),
        }
    }
}

impl Config {
    /// The config the host named `host` reads: the one read with its own
    /// store, where `[layers.<host>]` names one, holding each other host's;
    /// itself otherwise.
    #[must_use]
    pub fn on(mut self, host: &str) -> Self {
        let Some(mut layered) = self.layers.each.remove(host) else {
            return self;
        };
        layered.layers.each = std::mem::take(&mut self.layers.each);
        layered
    }

    /// The key its store is written at: `store`, or the host's own
    /// `layers.<host>.store`.
    #[must_use]
    pub fn store_key(&self) -> String {
        self.layers
            .on
            .as_ref()
            .map_or_else(|| STORE.to_owned(), |host| stored_at(host))
    }
}

/// The section each host's own store is written under.
pub(crate) const LAYERS: &str = "layers";

/// The key of the store every host without one of its own reads.
pub(crate) const STORE: &str = "store";

/// The key of the store the host named `host` reads.
pub(crate) fn stored_at(host: &str) -> String {
    format!("{LAYERS}.{host}.{STORE}")
}
