use herald_core::{RecordKind, SecretRef};
use herald_ports::RecordOptions;

use super::*;
use crate::{Local, Opened, Opening};

/// Options of a kind that keeps every default.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plain {
    key: Option<SecretRef>,
}

impl StoreConfig for Plain {
    fn kind(&self) -> &'static str {
        "plain"
    }

    fn key(&self) -> Option<&SecretRef> {
        self.key.as_ref()
    }

    fn open<'s, 'o: 's>(
        &'s self,
        _: Arc<dyn Opening + 'o>,
        _: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(std::future::ready(Ok(Opened::Posts)))
    }
}

/// Options of another kind, which names a token beside its key.
#[derive(Debug, PartialEq, Eq)]
struct Tokened;

impl StoreConfig for Tokened {
    fn kind(&self) -> &'static str {
        "tokened"
    }

    fn key(&self) -> Option<&SecretRef> {
        None
    }

    fn named(&self) -> Vec<&str> {
        vec!["TOKEN"]
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        _: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            opening.secret("TOKEN", "the store reads with it").await?;
            Ok(Opened::Posts)
        })
    }
}

fn sealed() -> Plain {
    Plain {
        key: Some(SecretRef {
            secret: "KEY".to_owned(),
        }),
    }
}

#[test]
fn a_store_keeps_every_kind_itself_and_says_nothing_where_its_kind_keeps_the_defaults() {
    let store = ConfiguredStore::new(sealed());
    for kind in [
        RecordKind::Subscriptions,
        RecordKind::Pins,
        RecordKind::Notes,
        RecordKind::Latest,
        RecordKind::Keys,
    ] {
        assert!(store.keeps(kind));
        assert_eq!(store.kept_by(kind), None);
    }
    assert!(!store.reads_posts());
    assert!(store.keeps_deliveries());
    assert!(store.keeps_decisions());
    assert!(store.keeps_pulls());
    assert!(store.keeps_recalls());
    assert!(store.keeps_actions());
    assert!(store.keeps_tokens());
    assert_eq!(store.note(), None);
    assert_eq!(store.needs(), None);
    assert_eq!(store.writes_with(), None);
    assert_eq!(store.app(), None);
    assert_eq!(store.checked(), Ok(()));
    assert_eq!(store.withheld(), None);
    assert_eq!(store.loosened(), Vec::<(&str, &str)>::new());
    assert_eq!(store.most_record(), None);
    assert_eq!(store.kind(), "plain");
}

#[test]
fn a_store_names_its_secrets_and_then_its_key() {
    assert_eq!(ConfiguredStore::new(sealed()).secrets(), vec!["KEY"]);
    assert_eq!(
        ConfiguredStore::new(Plain { key: None }).secrets(),
        Vec::<&str>::new()
    );
    assert_eq!(ConfiguredStore::new(Tokened).secrets(), vec!["TOKEN"]);
}

#[test]
fn a_store_is_read_as_its_own_kind_and_equal_only_to_the_same_options() {
    let store = ConfiguredStore::new(sealed());
    assert_eq!(store.of::<Plain>(), Some(&sealed()));
    assert_eq!(store.of::<Tokened>(), None);
    assert_eq!(store, store.clone());
    assert_eq!(store, ConfiguredStore::new(sealed()));
    assert_ne!(store, ConfiguredStore::new(Plain { key: None }));
    assert_ne!(store, ConfiguredStore::new(Tokened));
    assert_eq!(format!("{store:?}"), format!("{:?}", sealed()));
}

#[test]
fn a_store_opens_through_what_its_host_offers() {
    let opening: Arc<dyn Opening> = Arc::new(crate::opening::tests::bare(&[]));
    let posts = pollster::block_on(
        ConfiguredStore::new(sealed()).open(Arc::clone(&opening), RecordOptions::default()),
    );
    assert!(matches!(posts, Ok(Opened::Posts)));
    let tokened =
        pollster::block_on(ConfiguredStore::new(Tokened).open(opening, RecordOptions::default()));
    assert_eq!(
        tokened.err(),
        Some("TOKEN is not set; the store reads with it".to_owned())
    );
}

#[test]
fn a_store_s_api_is_refused_by_its_key_where_it_is_no_web_address() {
    let example = "https://forge.example/api/v1";
    assert_eq!(api_checked(None, example), Ok(()));
    assert_eq!(api_checked(Some(example), example), Ok(()));
    assert_eq!(
        api_checked(Some("forge.example"), example),
        Err((
            "api",
            "\"forge.example\" is not a web address; give the API's base URL, such as https://forge.example/api/v1"
                .to_owned()
        ))
    );
}
