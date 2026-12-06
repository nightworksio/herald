use std::sync::Arc;

use herald_core::{RecordKind, SecretRef};
use herald_kinds::{Host, Local, Opened, Opening, Permit, StoreConfig, StoreKind};
use herald_ports::RecordOptions;
use schemars::JsonSchema;
use serde::Deserialize;

/// The markers store's options in `herald.toml`: none beside its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename = "Options")]
pub struct MarkersOptions {}

/// The destinations' own posts, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkersKind {}

impl StoreKind for MarkersKind {
    const NAME: &str = "markers";
    const DESCRIPTION: &str = "The destinations' own posts.";
    const RETAINED: bool = false;
    const PERMITS: &[Permit] = &[];
    const HOSTS: &[Host] = &[];
    const CARRIES: &[&str] = &[];

    type Options = MarkersOptions;
}

impl StoreConfig for MarkersOptions {
    fn kind(&self) -> &'static str {
        MarkersKind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        None
    }

    fn keeps(&self, _: RecordKind) -> bool {
        false
    }

    fn reads_posts(&self) -> bool {
        true
    }

    fn keeps_decisions(&self) -> bool {
        false
    }

    fn keeps_pulls(&self) -> bool {
        false
    }

    fn keeps_recalls(&self) -> bool {
        false
    }

    fn keeps_actions(&self) -> bool {
        false
    }

    fn keeps_tokens(&self) -> bool {
        false
    }

    fn keeps_deliveries(&self) -> bool {
        false
    }

    fn open<'s, 'o: 's>(
        &'s self,
        _: Arc<dyn Opening + 'o>,
        _: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(std::future::ready(Ok(Opened::Posts)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_options_are_a_markers_store() {
        let options = MarkersOptions {};
        assert_eq!(options.kind(), "markers");
        assert_eq!(MarkersKind::NAME, "markers");
        assert_eq!(options.key(), None);
        assert_eq!(options.named(), Vec::<&str>::new());
        assert_eq!(options.note(), None);
        assert!(!options.keeps(RecordKind::Pins));
        assert_eq!(options.kept_by(RecordKind::Pins), None);
        assert!(options.reads_posts());
        assert!(!options.keeps_deliveries());
        assert!(!options.keeps_tokens());
        assert!(!options.keeps_decisions());
        assert!(!options.keeps_pulls());
        assert!(!options.keeps_recalls());
        assert!(!options.keeps_actions());
    }
}
