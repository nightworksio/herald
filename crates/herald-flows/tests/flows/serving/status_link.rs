//! The status page by link: the key made once and kept in the store, a
//! link signed under it opening the page until it ends, and a replaced key
//! ending every link signed under the one it replaces (ADR-0099 decision 6).

use herald_core::{ActivityDay, Happened, Happening, LinkKey, RunKind, Visibility};
use herald_flows::{kept_key, replaced_key, signed_link};
use herald_pages::{LINK_LASTS, Link};
use herald_ports::{Activity as _, LinkKeys, StoreError, Version, Versioned, Written};
use jiff::{SignedDuration, Timestamp};
use std::sync::atomic::{AtomicBool, Ordering};

use super::*;

const KEY: &str = "first-key";
const NEW: &str = "second-key";

fn linked() -> World {
    let text = format!("{}[status]\nserve = true\n", config_text());
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let world = World::with(config, Script::default());
    let mut day = ActivityDay::of(at());
    day.entries = vec![Happened {
        at: at(),
        run: RunKind::Server,
        did: Happening::Event {
            source: "gate".to_owned(),
            identity: "github:cli/cli#7".to_owned(),
            kind: "release".to_owned(),
            project: "cli/cli".to_owned(),
            visibility: Some(Visibility::Public),
            origin: None,
            routes: Vec::new(),
        },
    }];
    pollster::block_on(world.store.inner.put_activity_day(&day, None)).unwrap();
    world
}

fn key(world: &World, made: &str) -> LinkKey {
    pollster::block_on(kept_key(&world.store, Some(made.to_owned()))).unwrap()
}

fn link(key: &LinkKey, now: Timestamp) -> Link {
    pollster::block_on(signed_link(&FakeSigner, key, now)).unwrap()
}

fn opened(world: &World, query: Option<&str>) -> Answered {
    world.answer(&Inbound {
        query,
        ..get("/status")
    })
}

fn why(answered: &Answered) -> (u16, Option<&str>) {
    (answered.reply.status, answered.refused.as_deref())
}

const UNOPENED: &str = "the status page's link has ended, or is not signed under the key the store keeps; herald status --link prints a new one";
const UNLINKED: &str =
    "the status page was asked for with no link; herald status --link prints one";
const KEYLESS: &str =
    "the status page was asked for by link where the store keeps no key for links";

#[test]
fn a_link_signed_under_the_kept_key_opens_the_page_until_it_ends() {
    let world = linked();
    let kept = key(&world, KEY);
    let made = link(&kept, at());
    assert_eq!(made.until, at() + LINK_LASTS);
    let parted = link(&kept, at() + SignedDuration::from_millis(500));
    assert_eq!(parted.until, made.until);
    assert_eq!(Link::parse(&parted.query()), Some(parted));
    let shown = opened(&world, Some(&made.query()));
    let (status, kind, body) = said(&shown);
    assert_eq!((status, kind), (200, "text/html; charset=utf-8"));
    assert!(body.contains("github:cli/cli#7"), "{body}");
    for (name, value) in herald_pages::HEADERS {
        let held = shown.reply.headers.iter().find(|(named, _)| named == name);
        assert_eq!(held.map(|(_, held)| held.as_str()), Some(value), "{name}");
    }
    world.at(made.until - SignedDuration::from_secs(1));
    assert_eq!(opened(&world, Some(&made.query())).reply.status, 200);
    world.at(made.until);
    let ended = opened(&world, Some(&made.query()));
    assert_eq!(why(&ended), (403, Some(UNOPENED)));
    assert!(!String::from_utf8_lossy(&ended.reply.body).contains("cli/cli"));
}

#[test]
fn a_link_not_signed_under_the_kept_key_or_ending_too_late_opens_nothing() {
    let world = linked();
    let kept = key(&world, KEY);
    let other = link(
        &LinkKey {
            key: NEW.to_owned(),
        },
        at(),
    );
    assert_eq!(
        why(&opened(&world, Some(&other.query()))),
        (403, Some(UNOPENED))
    );
    let late = link(&kept, at() + SignedDuration::from_secs(1));
    assert_eq!(
        why(&opened(&world, Some(&late.query()))),
        (403, Some(UNOPENED))
    );
    let mut moved = link(&kept, at());
    moved.until -= SignedDuration::from_secs(1);
    assert_eq!(
        why(&opened(&world, Some(&moved.query()))),
        (403, Some(UNOPENED))
    );
    for query in [None, Some(""), Some("until=1"), Some("signature=AQ")] {
        assert_eq!(
            why(&opened(&world, query)),
            (403, Some(UNLINKED)),
            "{query:?}"
        );
    }
}

#[test]
fn a_replaced_key_ends_every_link_signed_under_the_key_it_replaces() {
    let world = linked();
    let before = link(&key(&world, KEY), at());
    assert_eq!(opened(&world, Some(&before.query())).reply.status, 200);
    let replaced = pollster::block_on(replaced_key(&world.store, Some(NEW.to_owned()))).unwrap();
    assert_eq!(replaced.key, NEW);
    assert_eq!(key(&world, "unused"), replaced);
    assert_eq!(
        why(&opened(&world, Some(&before.query()))),
        (403, Some(UNOPENED))
    );
    let after = link(&replaced, at());
    assert_eq!(opened(&world, Some(&after.query())).reply.status, 200);
}

#[test]
fn a_store_holding_no_key_or_unread_opens_no_link() {
    let mut world = linked();
    let made = link(
        &LinkKey {
            key: KEY.to_owned(),
        },
        at(),
    );
    assert_eq!(
        why(&opened(&world, Some(&made.query()))),
        (403, Some(KEYLESS))
    );
    world.store.fault = Fault::KeepsNoLinkKey;
    assert_eq!(
        why(&opened(&world, Some(&made.query()))),
        (403, Some(KEYLESS))
    );
    world.store.fault = Fault::ReadsLinkKey;
    let unread = opened(&world, Some(&made.query()));
    assert_eq!(unread.reply.status, 503);
    assert!(
        unread.refused.as_deref().is_some_and(
            |why| why.starts_with("the key for the status page's links could not be read")
        ),
        "{unread:?}"
    );
}

#[test]
fn a_key_is_made_once_and_every_later_run_reads_it() {
    let world = linked();
    assert_eq!(key(&world, KEY).key, KEY);
    assert_eq!(key(&world, NEW).key, KEY);
    assert_eq!(
        pollster::block_on(kept_key(&world.store, None)).map(|kept| kept.key),
        Ok(KEY.to_owned())
    );
    let unmade = linked();
    assert_eq!(
        pollster::block_on(kept_key(&unmade.store, None)),
        Err(
            "the system's random generator failed, so no key for the status page's links was made"
                .to_owned()
        )
    );
    assert_eq!(
        pollster::block_on(replaced_key(&unmade.store, None)),
        Err(
            "the system's random generator failed, so no key for the status page's links was made"
                .to_owned()
        )
    );
}

/// A store another run writes the key to between its read and its write.
struct Raced(AtomicBool);

impl LinkKeys for Raced {
    async fn link_key(&self) -> Result<Option<Versioned<LinkKey>>, StoreError> {
        Ok(self.0.load(Ordering::Relaxed).then(|| Versioned {
            value: LinkKey {
                key: NEW.to_owned(),
            },
            version: Version(1),
        }))
    }

    async fn put_link_key(&self, _: &LinkKey, _: Option<Version>) -> Result<Written, StoreError> {
        self.0.store(true, Ordering::Relaxed);
        Ok(Written::Conflict)
    }
}

/// A host that signs nothing.
struct Unsigning;

impl Signer for Unsigning {
    async fn sign(
        &self,
        _: Algorithm,
        key: &Secret<String>,
        _: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        Err(CryptoError::Unsealable {
            name: key.name().unwrap_or_default().to_owned(),
        })
    }

    async fn public(&self, _: Algorithm, key: &Secret<String>) -> Result<Vec<u8>, CryptoError> {
        Err(CryptoError::Unsealable {
            name: key.name().unwrap_or_default().to_owned(),
        })
    }
}

#[test]
fn a_key_another_run_kept_first_is_the_one_read() {
    let raced = Raced(AtomicBool::new(false));
    assert_eq!(
        pollster::block_on(kept_key(&raced, Some(KEY.to_owned()))).map(|kept| kept.key),
        Ok(NEW.to_owned())
    );
}

#[test]
fn a_key_the_store_cannot_keep_or_replace_is_said_so() {
    let mut world = linked();
    let kept = |world: &World| pollster::block_on(kept_key(&world.store, Some(KEY.to_owned())));
    let replaced =
        |world: &World| pollster::block_on(replaced_key(&world.store, Some(NEW.to_owned())));
    world.store.fault = Fault::LinkKeyConflict;
    assert_eq!(
        kept(&world),
        Err("the store said a key for the status page's links was kept, then held none".to_owned())
    );
    assert_eq!(
        replaced(&world),
        Err("another run made or replaced the key for the status page's links at once; run this again".to_owned())
    );
    world.store.fault = Fault::WritesLinkKey;
    for (said, done) in [("kept", kept(&world)), ("replaced", replaced(&world))] {
        let error = done.unwrap_err();
        assert!(
            error.starts_with(&format!(
                "the key for the status page's links could not be {said}: "
            )),
            "{error}"
        );
    }
    world.store.fault = Fault::ReadsLinkKey;
    for done in [kept(&world), replaced(&world)] {
        let error = done.unwrap_err();
        assert!(
            error.starts_with("the key for the status page's links could not be read: "),
            "{error}"
        );
    }
}

#[test]
fn a_link_is_not_made_past_the_last_time_or_by_a_host_that_cannot_sign() {
    let kept = LinkKey {
        key: KEY.to_owned(),
    };
    assert!(
        pollster::block_on(signed_link(&FakeSigner, &kept, Timestamp::MAX))
            .unwrap_err()
            .starts_with("a link made now cannot end: ")
    );
    assert_eq!(
        pollster::block_on(signed_link(&Unsigning, &kept, at())),
        Err("the status page's link could not be signed: nothing can be sealed under the secret the status page's link key on this host".to_owned())
    );
}
