//! GitHub's release event and releases API, read from what GitHub sends.

use herald_core::PrereleaseRule;
use herald_core::{Kind, prerelease_version};
use herald_sources_forge::{Forge, Hooked, Signals};
use herald_wire::SourceError;
use lunarlight_forge::MOST_NUMBER;
use proptest::prelude::*;
use serde_json::{Value, json};

const EVENT: &str = include_str!("../../fixtures/github/release-event.reference.json");

fn edited(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut payload: Value = serde_json::from_str(EVENT).unwrap();
    edit(&mut payload);
    serde_json::to_vec(&payload).unwrap()
}

const RELEASE: (&str, &str) = ("X-GitHub-Event", "release");

#[test]
fn a_webhook_of_the_source_s_published_release_announces_it() {
    let hooked = Forge::GitHub.hooked(
        (&[RELEASE], EVENT.as_bytes()),
        ("CLI/cli", "github.com"),
        &Signals::default(),
    );
    let origin = herald_core::Origin {
        forge: "github".to_owned(),
        host: "github.com".to_owned(),
        owner: "cli".to_owned(),
        repository: "cli/cli".to_owned(),
        id: "212613049".to_owned(),
        topics: vec![],
        properties: std::collections::BTreeMap::new(),
        visibility: herald_core::Visibility::Public,
        areas: None,
        source: None,
    };
    assert_eq!(
        hooked,
        Ok(Hooked::Event(
            Forge::GitHub
                .event(EVENT.as_bytes(), PrereleaseRule::default())
                .unwrap()
                .unwrap()
                .from_origin(origin)
        ))
    );
}

#[test]
fn a_webhook_s_release_announces_nothing_where_the_source_takes_tags_alone() {
    let tags = Signals {
        taken: [herald_core::Signal::Tag].into(),
        prerelease: PrereleaseRule::Either,
    };
    let unsignalled = Ok(Hooked::Nothing(
        "the source announces no releases of the repository",
    ));
    assert_eq!(
        Forge::GitHub.hooked(
            (&[RELEASE], EVENT.as_bytes()),
            ("cli/cli", "github.com"),
            &tags
        ),
        unsignalled
    );
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[RELEASE], EVENT.as_bytes()),
            ("cli", false),
            (&herald_core::Selection::default(), &|_| tags.clone()),
        ),
        unsignalled
    );
}

#[test]
fn a_webhook_s_release_is_a_pre_release_as_its_repository_s_rule_tells() {
    let candidate = edited(|payload| {
        payload["release"]["tag_name"] = json!("v3.0.0-rc.1");
        payload["release"]["prerelease"] = json!(false);
    });
    let ruled = |rule| Signals {
        prerelease: rule,
        ..Signals::default()
    };
    let marked = |hooked: Result<Hooked, SourceError>| match hooked {
        Ok(Hooked::Event(event) | Hooked::Member { event, .. }) => {
            (event.prerelease(), event.signal())
        }
        other => panic!("{other:?}"),
    };
    let release = Some(herald_core::Signal::Release);
    for (rule, prerelease) in [
        (PrereleaseRule::Either, true),
        (PrereleaseRule::Flag, false),
        (PrereleaseRule::Tag, true),
    ] {
        assert_eq!(
            marked(Forge::GitHub.hooked(
                (&[RELEASE], &candidate),
                ("cli/cli", "github.com"),
                &ruled(rule)
            )),
            (prerelease, release)
        );
        assert_eq!(
            marked(Forge::GitHub.hooked_owned(
                (&[RELEASE], &candidate),
                ("cli", false),
                (&herald_core::Selection::default(), &|name: &str| {
                    assert_eq!(name, "cli");
                    ruled(rule)
                }),
            )),
            (prerelease, release)
        );
    }
}

#[test]
fn an_owner_s_webhook_of_a_repository_it_takes_announces_its_member_s_release() {
    let selection = herald_core::Selection::default();
    let event = Forge::GitHub
        .event(EVENT.as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[RELEASE], EVENT.as_bytes()),
            ("CLI", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Member {
            event,
            id: "212613049".to_owned(),
            visibility: Some(herald_core::Visibility::Public),
        })
    );
    let private = edited(|payload| payload["repository"]["visibility"] = json!("private"));
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[RELEASE], &private),
            ("cli", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Nothing(
            "the repository is not one the source takes"
        ))
    );
    let flagged = edited(|payload| {
        payload["repository"]
            .as_object_mut()
            .unwrap()
            .remove("visibility");
        payload["repository"]["private"] = json!(true);
    });
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[RELEASE], &flagged),
            ("cli", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Nothing(
            "the repository is not one the source takes"
        ))
    );
    let Err(SourceError::Unreadable { reason, .. }) = Forge::GitHub.hooked_owned(
        (&[RELEASE], EVENT.as_bytes()),
        ("neovim", true),
        (&selection, &|_| Signals::default()),
    ) else {
        panic!("a delivery of another owner's repository is refused");
    };
    assert_eq!(
        reason,
        "it is not of a repository neovim, the owner its source names, holds"
    );
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[], EVENT.as_bytes()),
            ("cli", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Nothing(
            "the delivery is not of a release, a tag, a package or the owner's repositories"
        ))
    );
    let created = edited(|payload| payload["action"] = json!("created"));
    assert_eq!(
        Forge::GitHub.hooked_owned(
            (&[RELEASE], &created),
            ("cli", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Nothing(
            "the release is not published, or is a draft"
        ))
    );
}

#[test]
fn a_webhook_of_a_release_edited_announces_it_marked_as_an_edit() {
    let changed = edited(|payload| payload["action"] = json!("edited"));
    let Ok(Hooked::Event(event)) = Forge::GitHub.hooked(
        (&[RELEASE], &changed),
        ("cli/cli", "github.com"),
        &Signals::default(),
    ) else {
        panic!("an edited release is announced as an edit");
    };
    assert!(event.edited());
    let Ok(Hooked::Event(first)) = Forge::GitHub.hooked(
        (&[RELEASE], EVENT.as_bytes()),
        ("cli/cli", "github.com"),
        &Signals::default(),
    ) else {
        panic!("a published release is announced");
    };
    assert!(!first.edited());
    assert_eq!(first.identity(), event.identity());
    let deleted = edited(|payload| payload["action"] = json!("deleted"));
    let Ok(Hooked::Event(withdrawn)) = Forge::GitHub.hooked(
        (&[RELEASE], &deleted),
        ("cli/cli", "github.com"),
        &Signals::default(),
    ) else {
        panic!("a deleted release is announced as withdrawn");
    };
    assert!(withdrawn.withdrawn() && !withdrawn.edited() && !first.withdrawn());
    assert_eq!(withdrawn.identity(), first.identity());
}

#[test]
fn a_webhook_of_another_event_or_an_unpublished_release_announces_nothing() {
    for headers in [&[("X-GitHub-Event", "ping")][..], &[]] {
        assert_eq!(
            Forge::GitHub.hooked(
                (headers, b"{\"zen\":\"x\"}"),
                ("cli/cli", "github.com"),
                &Signals::default()
            ),
            Ok(Hooked::Nothing(
                "the delivery is not of a release, a tag or a package"
            ))
        );
    }
    let created = edited(|payload| payload["action"] = json!("created"));
    assert_eq!(
        Forge::GitHub.hooked(
            (&[RELEASE], &created),
            ("cli/cli", "github.com"),
            &Signals::default()
        ),
        Ok(Hooked::Nothing(
            "the release is not published, or is a draft"
        ))
    );
}

#[test]
fn the_identity_names_the_host_of_the_release_s_page_as_a_client_reads_it() {
    let page = |url: &str| edited(|payload| payload["release"]["html_url"] = json!(url));
    let read = Forge::GitHub
        .event(
            &page("https://bot:secret@GitHub.Example:8443/o/r/releases/tag/v1"),
            PrereleaseRule::default(),
        )
        .unwrap()
        .unwrap();
    assert!(read.identity().as_str().starts_with("github.example/"));
    let bracketed = Forge::GitHub
        .event(
            &page("https://[2001:db8::1]/o/r/releases/tag/v1"),
            PrereleaseRule::default(),
        )
        .unwrap()
        .unwrap();
    assert!(bracketed.identity().as_str().starts_with("[2001:db8::1]/"));
    assert_eq!(
        Forge::GitHub
            .event(&page("o/r/releases/tag/v1"), PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        SourceError::Unreadable {
            what: "GitHub's release event",
            reason: "the page it links names no host".to_owned(),
        }
        .to_string()
    );
}

#[test]
fn a_webhook_of_another_repository_or_of_no_release_is_refused() {
    let elsewhere = Forge::GitHub.hooked(
        (&[RELEASE], EVENT.as_bytes()),
        ("other/repo", "github.com"),
        &Signals::default(),
    );
    assert_eq!(
        elsewhere.unwrap_err().to_string(),
        SourceError::Unreadable {
            what: "GitHub's release event",
            reason: "it is not of other/repo, the repository its source names".to_owned(),
        }
        .to_string()
    );
    let unnamed = edited(|payload| payload["repository"]["full_name"] = json!(7));
    assert_eq!(
        Forge::GitHub
            .hooked(
                (&[RELEASE], &unnamed),
                ("cli/cli", "github.com"),
                &Signals::default()
            )
            .unwrap_err()
            .to_string(),
        "GitHub's release event could not be read: the forge's answer is not the JSON it should be"
    );
    assert_eq!(
        Forge::GitHub
            .hooked(
                (&[RELEASE], b"{}"),
                ("cli/cli", "github.com"),
                &Signals::default()
            )
            .unwrap_err()
            .to_string(),
        "GitHub's release event could not be read: the forge's answer is not the JSON it should be"
    );
}

#[test]
fn a_published_release_event_becomes_an_event() {
    let event = Forge::GitHub
        .event(EVENT.as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert_eq!(event.identity().as_str(), "github.com/212613049/v2.103.3");
    assert_eq!(event.kind(), &Kind::RELEASE);
    assert_eq!(event.project(), "cli");
    assert_eq!(event.version(), Some("v2.103.3"));
    assert_eq!(event.title(), "GitHub CLI 2.103.3");
    assert!(event.body().starts_with("## What's Changed"));
    assert_eq!(
        event.link("release"),
        Some("https://github.com/cli/cli/releases/tag/v2.103.3")
    );
    assert!(!event.prerelease());
    assert_eq!(event.occurred().to_string(), "2026-10-26T19:20:08Z");
}

#[test]
fn only_a_published_release_that_is_not_a_draft_announces() {
    let created = edited(|payload| payload["action"] = json!("created"));
    assert_eq!(
        Forge::GitHub.event(&created, PrereleaseRule::default()),
        Ok(None)
    );
    let draft = edited(|payload| payload["release"]["draft"] = json!(true));
    assert_eq!(
        Forge::GitHub.event(&draft, PrereleaseRule::default()),
        Ok(None)
    );
}

#[test]
fn a_tag_with_a_pre_release_part_is_a_pre_release_and_a_nameless_release_takes_its_tag() {
    let candidate = edited(|payload| {
        payload["release"]["tag_name"] = json!("v3.0.0-rc.1");
        payload["release"]["name"] = json!("  ");
        payload["release"]["body"] = json!(null);
    });
    let event = Forge::GitHub
        .event(&candidate, PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert!(event.prerelease());
    assert_eq!(event.title(), "v3.0.0-rc.1");
    assert_eq!(event.body(), "");
}

#[test]
fn what_is_not_a_release_event_says_why() {
    let unpublished = edited(|payload| payload["release"]["published_at"] = json!(null));
    assert_eq!(
        Forge::GitHub
            .event(&unpublished, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitHub's release event could not be read: a published release has no publication time"
    );
    let unnumbered = edited(|payload| payload["repository"]["id"] = json!(null));
    assert_eq!(
        Forge::GitHub
            .event(&unnumbered, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitHub's release event could not be read: its repository has no id"
    );
    let error = Forge::GitHub
        .event(b"{\"action\":\"published\"}", PrereleaseRule::default())
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "GitHub's release event could not be read: the forge's answer is not the JSON it should be"
    );
    let huge = vec![b' '; 4_194_305];
    assert_eq!(
        Forge::GitHub
            .event(&huge, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitHub's release event is larger than the 4194304 bytes herald reads"
    );
    assert_eq!(
        Forge::GitHub
            .event(&huge[..4_194_304], PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitHub's release event could not be read: the forge's answer is not the JSON it should be"
    );
}

fn payload(tag: &str, host: &str, id: u64, prerelease: bool) -> Vec<u8> {
    edited(|payload| {
        payload["release"]["tag_name"] = json!(tag);
        payload["release"]["prerelease"] = json!(prerelease);
        payload["release"]["html_url"] =
            json!(format!("https://{host}:8443/o/r/releases/tag/{tag}"));
        payload["repository"]["id"] = json!(id);
    })
}

proptest! {
    #[test]
    fn any_bytes_are_an_event_nothing_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = Forge::GitHub.event(&bytes, PrereleaseRule::default());
    }

    #[test]
    fn the_identity_is_the_host_the_repository_id_and_the_tag(
        tag in "[a-z0-9.+-]{1,20}",
        host in "[a-z]{1,10}\\.example",
        id in 0..=MOST_NUMBER,
        flagged in any::<bool>(),
    ) {
        let event = Forge::GitHub.event(&payload(&tag, &host, id, flagged), PrereleaseRule::default()).unwrap().unwrap();
        prop_assert_eq!(event.identity().as_str(), format!("{host}/{id}/{tag}"));
        prop_assert_eq!(event.prerelease(), flagged || prerelease_version(&tag));
    }
}

#[test]
fn a_webhook_s_release_is_from_a_repository_with_the_properties_github_sets_on_it() {
    let payload = edited(|payload| {
        payload["repository"]["custom_properties"] =
            json!({"team": "media", "tier": ["core", "edge"], "unset": null});
    });
    let hooked = Forge::GitHub.hooked(
        (&[RELEASE], &payload),
        ("cli/cli", "github.com"),
        &Signals::default(),
    );
    let Ok(Hooked::Event(event)) = hooked else {
        panic!("{hooked:?}");
    };
    assert_eq!(
        event.origin().unwrap().properties,
        [
            ("team".to_owned(), vec!["media".to_owned()]),
            (
                "tier".to_owned(),
                vec!["core".to_owned(), "edge".to_owned()]
            ),
        ]
        .into()
    );
}

#[test]
fn a_release_with_nothing_to_call_it_by_makes_no_event() {
    let payload = edited(|payload| {
        payload["release"]["name"] = json!(null);
        payload["release"]["tag_name"] = json!(" ");
    });
    assert!(matches!(
        Forge::GitHub.event(&payload, PrereleaseRule::default()),
        Err(SourceError::Invalid { .. })
    ));
}
