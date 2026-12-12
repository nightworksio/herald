use std::time::Duration;

use fastly::kv_store::KVStore;
use herald_lunarlight::Herald;
use jiff::SignedDuration;
use lunarlight_store_fastly_kv::{Fastly, Layout, Names, Stamps, Undrawn};

/// The metadata of a deleted item. Fastly's delete takes no generation, so a
/// delete replaces the item at its generation with an empty item under this
/// mark, which reads as absent and which a write replaces at its generation.
const GONE: &str = "herald:gone";

/// A Fastly KV Store, kept by Lunarlight's Fastly KV store in herald's
/// layout: keys joined with `/`, the generation as the versionstamp, and a
/// deleted record's mark as herald writes it.
pub(super) type FastlyKv = Herald<lunarlight_store_fastly_kv::FastlyKv<Fastly, Undrawn>>;

/// herald's layout of a KV Store.
fn layout() -> Layout {
    Layout {
        names: Names::Joined('/'),
        stamps: Stamps::Generation,
        tombstone: GONE.to_owned(),
    }
}

/// The KV Store named `name`, a deleted record's mark kept for `tombstone`.
pub(super) fn opened(name: &str, tombstone: SignedDuration) -> Result<FastlyKv, String> {
    let tombstone = Duration::try_from(tombstone)
        .map_err(|_| format!("a tombstone of {tombstone:#} is no time Fastly keeps"))?;
    match KVStore::open(name) {
        Ok(Some(_)) => {}
        Ok(None) => {
            return Err(format!(
                "the service is not linked to a KV Store named {name}"
            ));
        }
        Err(error) => return Err(error.to_string()),
    }
    let items = Fastly::open(name).map_err(|error| error.reason().to_owned())?;
    lunarlight_store_fastly_kv::FastlyKv::generations_overwrite_protection_unproven(items)
        .remembering(tombstone)
        .laid_out(layout())
        .map(Herald)
        .map_err(|error| error.reason().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herald_s_layout_is_lunarlight_s_to_read_with_generations_as_versionstamps() {
        let layout = layout();
        assert_eq!(layout.names, Names::Joined('/'));
        assert_eq!(layout.stamps, Stamps::Generation);
        assert_eq!(layout.tombstone, "herald:gone");
    }
}
