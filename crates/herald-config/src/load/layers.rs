//! `[layers.<host>]`: each host's own store, read before the rest of the
//! file is read once for each (ADR-0002).

use super::{Loader, Value, list};
use crate::layers::{LAYERS, STORE};

/// Why a layer's table writes a key other than its store.
const STORE_ALONE: &str = "a layer sets its own store alone; remove it";

impl Loader<'_> {
    /// The key the store it reads is written at.
    pub(crate) fn store_at(&self) -> &str {
        &self.store_at
    }

    /// Each host `value`, the `[layers]` table, gives a store of its own,
    /// by the host's name, with the store's table.
    pub(super) fn layered<'i>(&mut self, value: Option<Value<'i>>) -> Vec<(String, Value<'i>)> {
        let Some((_, table)) = value.and_then(|value| self.table(value, LAYERS)) else {
            return Vec::new();
        };
        let hosts = self.kinds.host_names();
        let mut stores = Vec::new();
        for (host, layer) in table {
            let name = host.get_ref().to_string();
            let path = format!("{LAYERS}.{name}");
            if !hosts.contains(&name.as_str()) {
                self.error(
                    &host.span(),
                    &path,
                    format!("no host is named \"{name}\"; the hosts are {}", list(hosts)),
                );
                continue;
            }
            let Some((span, mut layer)) = self.table(layer, &path) else {
                continue;
            };
            let store = layer.remove(STORE);
            for (key, _) in &layer {
                self.error(
                    &key.span(),
                    &format!("{path}.{}", key.get_ref()),
                    STORE_ALONE,
                );
            }
            match store {
                Some(store) => stores.push((name, store)),
                None => self.error(
                    &span,
                    &path,
                    format!(
                        "give the host its store, [{path}.{STORE}] with kind = one of {}, or remove [{path}]",
                        list(&self.kinds.store_kinds())
                    ),
                ),
            }
        }
        stores
    }
}
