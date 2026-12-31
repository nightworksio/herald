//! Forgejo's release event and releases API, read from what Codeberg sends.

use herald_core::Kind;
use herald_core::PrereleaseRule;
use herald_sources_forge::{Forge, Hooked, Signals};
use proptest::prelude::*;
use serde_json::{Value, json};

const EVENT: &str = include_str!("../../fixtures/forgejo/release-event.reference.json");

#[test]
fn a_webhook_named_by_either_of_forgejo_s_event_headers_announces_its_release() {
    let origin = herald_core::Origin {
        forge: "forgejo".to_owned(),
        host: "codeberg.org".to_owned(),
        owner: "forgejo".to_owned(),
        repository: "forgejo/forgejo".to_owned(),
        id: "73144".to_owned(),
        topics: vec![
            "forge".to_owned(),
            "forgejo".to_owned(),
            "git".to_owned(),
            "self-hosted".to_owned(),
        ],
        properties: std::collections::BTreeMap::new(),
        visibility: herald_core::Visibility::Public,
        areas: None,
        source: None,
    };
    let event = Forge::Forgejo
        .event(EVENT.as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap()
        .from_origin(origin);
    for header in ["X-Forgejo-Event", "X-Gitea-Event"] {
        assert_eq!(
            Forge::Forgejo.hooked(
                (&[(header, "release")], EVENT.as_bytes()),
                ("forgejo/forgejo", "codeberg.org"),
                &Signals::default()
            ),
            Ok(Hooked::Event(event.clone()))
        );
    }
    assert_eq!(
        Forge::Forgejo.hooked(
            (&[("X-Gitea-Event", "push")], EVENT.as_bytes()),
            ("forgejo/forgejo", "codeberg.org"),
            &Signals::default()
        ),
        Ok(Hooked::Nothing(
            "the delivery is not of a release, a tag or a package"
        ))
    );
    assert!(
        Forge::Forgejo
            .hooked(
                (&[("X-Forgejo-Event", "release")], EVENT.as_bytes()),
                ("other/repo", "codeberg.org"),
                &Signals::default()
            )
            .is_err()
    );
}

#[test]
fn an_owner_s_webhook_is_admitted_by_the_repository_attributes_it_names() {
    const RELEASED: (&str, &str) = ("X-Forgejo-Event", "release");
    let taking = |selection: &herald_core::Selection| {
        Forge::Forgejo.hooked_owned(
            (&[RELEASED], EVENT.as_bytes()),
            ("forgejo", false),
            (selection, &|_| Signals::default()),
        )
    };
    assert!(matches!(
        taking(&herald_core::Selection {
            topics: vec!["git".to_owned()],
            language: vec!["go".to_owned()],
            properties: std::collections::BTreeMap::from([(
                "team".to_owned(),
                vec!["media".to_owned()],
            )]),
            ..herald_core::Selection::default()
        }),
        Ok(Hooked::Member { ref id, .. }) if id == "73144"
    ));
    for refusing in [
        herald_core::Selection {
            topics: vec!["media".to_owned()],
            ..herald_core::Selection::default()
        },
        herald_core::Selection {
            language: vec!["Rust".to_owned()],
            ..herald_core::Selection::default()
        },
    ] {
        assert_eq!(
            taking(&refusing),
            Ok(Hooked::Nothing(
                "the repository is not one the source takes"
            )),
            "{refusing:?}"
        );
    }
}

#[test]
fn a_published_release_event_becomes_an_event() {
    let event = Forge::Forgejo
        .event(EVENT.as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert_eq!(event.identity().as_str(), "codeberg.org/73144/v17.0.1");
    assert_eq!(event.kind(), &Kind::RELEASE);
    assert_eq!(event.project(), "forgejo");
    assert_eq!(event.title(), "v17.0.1");
    assert_eq!(
        event.link("release"),
        Some("https://codeberg.org/forgejo/forgejo/releases/tag/v17.0.1")
    );
    assert_eq!(event.occurred().to_string(), "2026-10-26T18:39:32Z");
    let mut updated: Value = serde_json::from_str(EVENT).unwrap();
    updated["action"] = json!("updated");
    let edited = Forge::Forgejo
        .event(updated.to_string().as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert!(edited.edited() && !event.edited());
    assert_eq!(edited.identity(), event.identity());
    updated["action"] = json!("deleted");
    let deleted = Forge::Forgejo
        .event(updated.to_string().as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert!(deleted.withdrawn() && !deleted.edited() && !event.withdrawn());
    assert_eq!(deleted.identity(), event.identity());
    updated["action"] = json!("created");
    assert_eq!(
        Forge::Forgejo.event(updated.to_string().as_bytes(), PrereleaseRule::default()),
        Ok(None)
    );
}

proptest! {
    #[test]
    fn any_bytes_are_an_event_nothing_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = Forge::Forgejo.event(&bytes, PrereleaseRule::default());
    }
}
