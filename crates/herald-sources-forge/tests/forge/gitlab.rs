//! GitLab's release hook and releases API, read from what GitLab sends.

use herald_core::Kind;
use herald_core::PrereleaseRule;
use herald_sources_forge::{Forge, Hooked, Signals};
use herald_wire::SourceError;
use proptest::prelude::*;
use serde_json::{Value, json};

const HOOK: &str = include_str!("../../fixtures/gitlab/release-hook.reference.json");

fn edited(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut payload: Value = serde_json::from_str(HOOK).unwrap();
    edit(&mut payload);
    serde_json::to_vec(&payload).unwrap()
}

#[test]
fn an_owner_s_release_hook_counts_a_subgroup_s_project_only_where_subgroups_says_so() {
    const RELEASED: (&str, &str) = ("X-Gitlab-Event", "Release Hook");
    let selection = herald_core::Selection::default();
    let nested = edited(|hook| {
        hook["project"]["path_with_namespace"] = json!("Gitlab-Org/tools/cli");
    });
    assert!(matches!(
        Forge::GitLab.hooked_owned((&[RELEASED], &nested), ("gitlab-org", true), (&selection, &|_| Signals::default())),
        Ok(Hooked::Member { ref id, .. }) if id == "34675721"
    ));
    assert!(
        Forge::GitLab
            .hooked_owned(
                (&[RELEASED], &nested),
                ("gitlab-org", false),
                (&selection, &|_| Signals::default())
            )
            .is_err()
    );
    assert!(
        Forge::GitLab
            .hooked_owned(
                (&[RELEASED], &nested),
                ("gitlab", true),
                (&selection, &|_| Signals::default())
            )
            .is_err()
    );
    let direct = Forge::GitLab.hooked_owned(
        (&[RELEASED], HOOK.as_bytes()),
        ("gitlab-org", false),
        (
            &herald_core::Selection {
                include: vec![herald_core::Glob::new("c?i").unwrap()],
                ..herald_core::Selection::default()
            },
            &|_| Signals::default(),
        ),
    );
    assert!(matches!(direct, Ok(Hooked::Member { .. })), "{direct:?}");
    let internal = edited(|hook| hook["project"]["visibility_level"] = json!(10));
    assert_eq!(
        Forge::GitLab.hooked_owned(
            (&[RELEASED], &internal),
            ("gitlab-org", false),
            (&selection, &|_| Signals::default())
        ),
        Ok(Hooked::Nothing(
            "the repository is not one the source takes"
        ))
    );
}

#[test]
fn a_release_hook_of_the_source_s_project_announces_its_release() {
    let release = [("X-Gitlab-Event", "Release Hook")];
    assert_eq!(
        Forge::GitLab.hooked(
            (&release, HOOK.as_bytes()),
            ("gitlab-org/cli", "gitlab.com"),
            &Signals::default()
        ),
        Ok(Hooked::Event(
            Forge::GitLab
                .event(HOOK.as_bytes(), PrereleaseRule::default())
                .unwrap()
                .unwrap()
                .from_origin(herald_core::Origin {
                    forge: "gitlab".to_owned(),
                    host: "gitlab.com".to_owned(),
                    owner: "gitlab-org".to_owned(),
                    repository: "gitlab-org/cli".to_owned(),
                    id: "34675721".to_owned(),
                    topics: vec![],
                    properties: std::collections::BTreeMap::new(),
                    visibility: herald_core::Visibility::Public,
                    areas: None,
                    source: None,
                })
        ))
    );
    let updated = {
        let mut hook: Value = serde_json::from_str(HOOK).unwrap();
        hook["action"] = json!("update");
        serde_json::to_vec(&hook).unwrap()
    };
    assert!(matches!(
        Forge::GitLab.hooked((&release, &updated), ("gitlab-org/cli", "gitlab.com"), &Signals::default()),
        Ok(Hooked::Event(event)) if event.edited()
    ));
    assert_eq!(
        Forge::GitLab.hooked(
            (&[("X-Gitlab-Event", "Push Hook")], HOOK.as_bytes()),
            ("gitlab-org/cli", "gitlab.com"),
            &Signals::default()
        ),
        Ok(Hooked::Nothing(
            "the delivery is not of a release, a tag or a package"
        ))
    );
    assert!(
        Forge::GitLab
            .hooked(
                (&release, HOOK.as_bytes()),
                ("gitlab-org/other", "gitlab.com"),
                &Signals::default()
            )
            .is_err()
    );
}

#[test]
fn a_created_release_hook_becomes_an_event() {
    let event = Forge::GitLab
        .event(HOOK.as_bytes(), PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert_eq!(event.identity().as_str(), "gitlab.com/34675721/v1.126.0");
    assert_eq!(event.kind(), &Kind::RELEASE);
    assert_eq!(event.project(), "cli");
    assert_eq!(event.version(), Some("v1.126.0"));
    assert_eq!(event.title(), "v1.126.0");
    assert!(event.body().starts_with("## Changelog"));
    assert_eq!(
        event.link("release"),
        Some("https://gitlab.com/gitlab-org/cli/-/releases/v1.126.0")
    );
    assert!(!event.prerelease());
    assert_eq!(event.occurred().to_string(), "2026-10-28T21:42:40Z");
}

#[test]
fn a_created_release_announces_an_updated_one_is_an_edit_and_a_tag_says_whether_it_is_a_pre_release()
 {
    let deleted = edited(|payload| payload["action"] = json!("delete"));
    let withdrawn = Forge::GitLab
        .event(&deleted, PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert!(withdrawn.withdrawn() && !withdrawn.edited());
    let other = edited(|payload| payload["action"] = json!("publish"));
    assert_eq!(
        Forge::GitLab.event(&other, PrereleaseRule::default()),
        Ok(None)
    );
    let updated = edited(|payload| payload["action"] = json!("update"));
    assert!(
        Forge::GitLab
            .event(&updated, PrereleaseRule::default())
            .unwrap()
            .unwrap()
            .edited()
    );
    let candidate = edited(|payload| {
        payload["tag"] = json!("v2.0.0-rc.1");
        payload["released_at"] = json!("2026-10-28T21:42:40.023Z");
    });
    let event = Forge::GitLab
        .event(&candidate, PrereleaseRule::default())
        .unwrap()
        .unwrap();
    assert!(event.prerelease());
    assert_eq!(event.occurred().to_string(), "2026-10-28T21:42:40.023Z");
}

#[test]
fn what_is_not_a_release_hook_says_why() {
    let pushed = edited(|payload| payload["object_kind"] = json!("push"));
    assert_eq!(
        Forge::GitLab
            .event(&pushed, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitLab's release event could not be read: it is a push hook, not a release hook"
    );
    let unreleased = edited(|payload| payload["released_at"] = json!(null));
    assert_eq!(
        Forge::GitLab
            .event(&unreleased, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitLab's release event could not be read: a published release has no publication time"
    );
    let missing = edited(|payload| {
        payload.as_object_mut().unwrap().remove("released_at");
    });
    assert_eq!(
        Forge::GitLab
            .event(&missing, PrereleaseRule::default())
            .unwrap_err()
            .to_string(),
        "GitLab's release event could not be read: a published release has no publication time"
    );
    let garbled = edited(|payload| payload["released_at"] = json!("last Tuesday UTC"));
    assert!(matches!(
        Forge::GitLab.event(&garbled, PrereleaseRule::default()),
        Err(SourceError::Unreadable { .. })
    ));
    let garbled = edited(|payload| payload["released_at"] = json!("last Tuesday"));
    assert!(matches!(
        Forge::GitLab.event(&garbled, PrereleaseRule::default()),
        Err(SourceError::Unreadable { .. })
    ));
}

proptest! {
    #[test]
    fn any_bytes_are_an_event_nothing_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = Forge::GitLab.event(&bytes, PrereleaseRule::default());
    }

    #[test]
    fn a_hook_s_time_reads_in_either_form(seconds in 0_i64..4_102_444_800) {
        let time = jiff::Timestamp::from_second(seconds).unwrap();
        let written = time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string();
        for form in [written, time.to_string()] {
            let event = Forge::GitLab
                .event(&edited(|payload| payload["released_at"] = json!(form)), PrereleaseRule::default())
                .unwrap()
                .unwrap();
            prop_assert_eq!(event.occurred(), time);
        }
    }
}
