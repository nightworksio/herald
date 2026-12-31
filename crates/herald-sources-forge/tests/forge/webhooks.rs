//! Each forge's webhook of a tag made or a package published, read as the
//! source it reaches says.

use herald_core::{PrereleaseRule, Selection, Signal};
use herald_sources_forge::{Forge, Hooked, Signals};

const OTHER_EVENT: &str = "the delivery is not of a release, a tag or a package";
const OWNED_OTHER_EVENT: &str =
    "the delivery is not of a release, a tag, a package or the owner's repositories";
const UNTAGGED: &str = "the source announces no tags of the repository";
const UNSELECTED: &str = "the repository is not one the source takes";
const DELETED: &str = "0000000000000000000000000000000000000000";
const UNPACKAGED: &str = "the source announces no packages of the repository";
const UNLINKED: &str = "the package is linked to no repository";

fn packages() -> Signals {
    Signals {
        taken: [Signal::Package].into(),
        prerelease: PrereleaseRule::Either,
    }
}

/// A package's delivery, its repository named where the forge names it:
/// Forgejo leaves the one beside the package empty.
fn published(forge: Forge, action: &str, linked: bool) -> String {
    let repository = if linked {
        r#"{"id":1,"name":"cli","full_name":"cli/cli"}"#
    } else {
        "null"
    };
    match forge {
        Forge::Forgejo => format!(
            r#"{{"action":"{action}","repository":null,"package":{{"name":"cli","type":"container","version":"v1","repository":{repository}}}}}"#
        ),
        Forge::GitHub | Forge::GitLab => format!(
            r#"{{"action":"{action}","package":{{"name":"cli","package_type":"container"}},"repository":{repository}}}"#
        ),
    }
}

fn tags() -> Signals {
    Signals {
        taken: [Signal::Tag].into(),
        prerelease: PrereleaseRule::Either,
    }
}

fn created(kind: &str) -> String {
    format!(
        r#"{{"ref":"v1","ref_type":"{kind}","repository":{{"id":1,"name":"cli","full_name":"cli/cli"}}}}"#
    )
}

fn pushed(after: &str) -> String {
    format!(
        r#"{{"object_kind":"tag_push","ref":"refs/tags/v1","before":"{DELETED}","after":"{after}","project":{{"id":1,"path_with_namespace":"cli/cli","visibility_level":20}}}}"#
    )
}

#[test]
fn a_webhook_of_a_tag_made_asks_a_poll_of_a_source_announcing_tags() {
    let cases = [
        (Forge::GitHub, ("X-GitHub-Event", "create"), created("tag")),
        (Forge::Forgejo, ("X-Gitea-Event", "create"), created("tag")),
        (
            Forge::GitLab,
            ("X-Gitlab-Event", "Tag Push Hook"),
            pushed("abc"),
        ),
    ];
    for (forge, header, payload) in &cases {
        let hooked = |repository: &str, signals: &Signals| {
            forge.hooked(
                (&[*header], payload.as_bytes()),
                (repository, "forge.example"),
                signals,
            )
        };
        assert_eq!(hooked("CLI/cli", &tags()), Ok(Hooked::Poll), "{forge:?}");
        assert_eq!(
            hooked("cli/cli", &Signals::default()),
            Ok(Hooked::Nothing(UNTAGGED))
        );
        assert!(hooked("cli/other", &tags()).is_err());
        let owned = |selection: &Selection| {
            forge.hooked_owned(
                (&[*header], payload.as_bytes()),
                ("cli", false),
                (selection, &|_| tags()),
            )
        };
        assert_eq!(owned(&Selection::default()), Ok(Hooked::Poll), "{forge:?}");
        let unselected = Selection {
            names: Some(vec!["other".to_owned()]),
            ..Selection::default()
        };
        assert_eq!(owned(&unselected), Ok(Hooked::Nothing(UNSELECTED)));
    }
}

#[test]
fn a_branch_a_deleted_tag_or_another_event_is_no_tag_made() {
    let (branch, deleted, tag) = (created("branch"), pushed(DELETED), created("tag"));
    let pushed = pushed("abc");
    for (forge, header, payload) in [
        (Forge::GitHub, ("X-GitHub-Event", "create"), branch.as_str()),
        (
            Forge::GitLab,
            ("X-Gitlab-Event", "Tag Push Hook"),
            deleted.as_str(),
        ),
        (Forge::GitHub, ("X-GitHub-Event", "push"), tag.as_str()),
        (
            Forge::GitLab,
            ("X-Gitlab-Event", "Push Hook"),
            pushed.as_str(),
        ),
        (Forge::GitHub, ("X-Other-Event", "create"), tag.as_str()),
    ] {
        assert_eq!(
            forge.hooked(
                (&[header], payload.as_bytes()),
                ("cli/cli", "forge.example"),
                &tags()
            ),
            Ok(Hooked::Nothing(OTHER_EVENT))
        );
        assert_eq!(
            forge.hooked_owned(
                (&[header], payload.as_bytes()),
                ("cli", false),
                (&Selection::default(), &|_| tags()),
            ),
            Ok(Hooked::Nothing(OWNED_OTHER_EVENT))
        );
    }
}

#[test]
fn a_webhook_of_a_package_published_asks_a_poll_of_a_source_announcing_packages() {
    let cases = [
        (
            Forge::GitHub,
            ("X-GitHub-Event", "registry_package"),
            "published",
        ),
        (Forge::GitHub, ("X-GitHub-Event", "package"), "updated"),
        (Forge::Forgejo, ("X-Forgejo-Event", "package"), "created"),
        (Forge::Forgejo, ("X-Gitea-Event", "package"), "created"),
    ];
    for (forge, header, action) in cases {
        let payload = published(forge, action, true);
        let hooked = |repository: &str, signals: &Signals| {
            forge.hooked(
                (&[header], payload.as_bytes()),
                (repository, "forge.example"),
                signals,
            )
        };
        assert_eq!(
            hooked("CLI/cli", &packages()),
            Ok(Hooked::Poll),
            "{forge:?}"
        );
        assert_eq!(
            hooked("cli/cli", &tags()),
            Ok(Hooked::Nothing(UNPACKAGED)),
            "{forge:?}"
        );
        assert!(hooked("cli/other", &packages()).is_err());
        let owned = |selection: &Selection, signals: Signals| {
            forge.hooked_owned(
                (&[header], payload.as_bytes()),
                ("cli", false),
                (selection, &move |_| signals.clone()),
            )
        };
        assert_eq!(
            owned(&Selection::default(), packages()),
            Ok(Hooked::Poll),
            "{forge:?}"
        );
        assert_eq!(
            owned(&Selection::default(), tags()),
            Ok(Hooked::Nothing(UNPACKAGED))
        );
        let unselected = Selection {
            names: Some(vec!["other".to_owned()]),
            ..Selection::default()
        };
        assert_eq!(
            owned(&unselected, packages()),
            Ok(Hooked::Nothing(UNSELECTED))
        );
        let unlinked = published(forge, action, false);
        assert_eq!(
            forge.hooked(
                (&[header], unlinked.as_bytes()),
                ("cli/cli", "forge.example"),
                &packages()
            ),
            Ok(Hooked::Nothing(UNLINKED))
        );
        assert_eq!(
            forge.hooked_owned(
                (&[header], unlinked.as_bytes()),
                ("cli", false),
                (&Selection::default(), &|_| packages()),
            ),
            Ok(Hooked::Nothing(UNLINKED))
        );
    }
}

#[test]
fn a_package_deleted_or_a_gitlab_delivery_is_no_package_published() {
    let deleted = published(Forge::GitHub, "deleted", true);
    let removed = published(Forge::Forgejo, "deleted", true);
    let changed = published(Forge::Forgejo, "published", true);
    let created = published(Forge::GitLab, "created", true);
    for (forge, header, payload) in [
        (
            Forge::GitHub,
            ("X-GitHub-Event", "registry_package"),
            deleted.as_str(),
        ),
        (
            Forge::Forgejo,
            ("X-Forgejo-Event", "package"),
            removed.as_str(),
        ),
        (
            Forge::Forgejo,
            ("X-Forgejo-Event", "package"),
            changed.as_str(),
        ),
        (
            Forge::GitLab,
            ("X-Gitlab-Event", "package"),
            created.as_str(),
        ),
    ] {
        assert_eq!(
            forge.hooked(
                (&[header], payload.as_bytes()),
                ("cli/cli", "forge.example"),
                &packages()
            ),
            Ok(Hooked::Nothing(OTHER_EVENT)),
            "{forge:?} {payload}"
        );
    }
}

#[test]
fn a_change_of_an_owner_s_repositories_has_its_source_list_it_again() {
    let repository = br#"{"action":"created","repository":{"id":1,"full_name":"CLI/new"}}"#;
    let installed = br#"{"action":"removed","installation":{"id":9,"account":{"login":"cli"}}}"#;
    for (forge, header, payload) in [
        (
            Forge::GitHub,
            ("X-GitHub-Event", "repository"),
            &repository[..],
        ),
        (
            Forge::GitHub,
            ("X-GitHub-Event", "installation_repositories"),
            &installed[..],
        ),
        (
            Forge::Forgejo,
            ("X-Forgejo-Event", "repository"),
            &repository[..],
        ),
    ] {
        assert_eq!(
            forge.hooked_owned(
                (&[header], payload),
                ("cli", false),
                (&Selection::default(), &|_| tags()),
            ),
            Ok(Hooked::Relist)
        );
        assert_eq!(
            forge.hooked_owned(
                (&[header], payload),
                ("neovim", false),
                (&Selection::default(), &|_| tags()),
            ),
            Err(herald_wire::SourceError::Unreadable {
                what: "a repository event",
                reason: "it is not of a repository neovim, the owner its source names, holds"
                    .to_owned(),
            })
        );
        assert_eq!(
            forge.hooked((&[header], payload), ("cli/cli", "forge.example"), &tags()),
            Ok(Hooked::Nothing(OTHER_EVENT))
        );
    }
    assert!(
        Forge::GitHub
            .hooked_owned(
                (&[("X-GitHub-Event", "repository")], b"{}"),
                ("cli", false),
                (&Selection::default(), &|_| tags()),
            )
            .is_err()
    );
}

#[test]
fn a_tag_s_or_a_package_s_delivery_that_is_not_its_json_is_refused() {
    for (header, what) in [
        (("X-GitHub-Event", "create"), "GitHub's tag"),
        (("X-GitHub-Event", "package"), "GitHub's packages"),
    ] {
        let refused = Err(herald_wire::SourceError::Unreadable {
            what,
            reason: "the forge's answer is not the JSON it should be".to_owned(),
        });
        assert_eq!(
            Forge::GitHub.hooked(
                (&[header], b"not json"),
                ("cli/cli", "github.com"),
                &Signals::default()
            ),
            refused
        );
        assert_eq!(
            Forge::GitHub.hooked_owned(
                (&[header], b"not json"),
                ("cli", false),
                (&Selection::default(), &|_| Signals::default()),
            ),
            refused
        );
    }
}

#[test]
fn a_repository_no_owner_holds_and_an_installation_on_no_account_change_nobody_s() {
    for (name, payload) in [
        (
            "repository",
            &br#"{"action":"created","repository":{"id":1,"full_name":"new"}}"#[..],
        ),
        (
            "installation_repositories",
            &br#"{"action":"added","installation":{"id":9}}"#[..],
        ),
    ] {
        assert!(
            Forge::GitHub
                .hooked_owned(
                    (&[("X-GitHub-Event", name)], payload),
                    ("cli", false),
                    (&Selection::default(), &|_| tags()),
                )
                .is_err(),
            "{name}"
        );
    }
}
