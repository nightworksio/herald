//! Each forge's deployment events, read from what each forge sends, as a
//! source announcing deployments takes them, by webhook, by an owner's
//! webhook and by a workflow run's own event.

use herald_core::{Attribute, Kind, Signal, Visibility};
use herald_kinds::{Fault, Hooked, SourceConfig, SourceKind};
use herald_sources_forge::{
    DeploymentAnnounce, DeploymentState, Deployments, FORGEJO_UNDEPLOYED, Forge, ForgeSource,
    ForgejoKind, GitHubKind, GitLabKind, SourceOptions, ci_deployment, of_a_deployment,
};
use proptest::prelude::*;

const GITHUB_STATUS: &str =
    include_str!("../../fixtures/github/deployment-status-event.reference.json");
const GITHUB_MADE: &str = include_str!("../../fixtures/github/deployment-event.reference.json");
const GITLAB: &str = include_str!("../../fixtures/gitlab/deployment-hook.reference.json");

fn options(repository: &str) -> SourceOptions {
    SourceOptions {
        repository: Some(repository.to_owned()),
        signals: Some(vec![Signal::Deployment]),
        ..SourceOptions::default()
    }
}

fn announced(source: &ForgeSource, header: (&str, &str), payload: &str) -> herald_core::Event {
    match source.hooked(&[header], payload.as_bytes()).unwrap() {
        Hooked::Event(event) => event,
        other => panic!("{other:?}"),
    }
}

fn refused(forge: Forge, options: SourceOptions) -> String {
    let checked: Result<ForgeSource, Fault> = match forge {
        Forge::GitHub => GitHubKind::checked(options),
        Forge::GitLab => GitLabKind::checked(options),
        Forge::Forgejo => ForgejoKind::checked(options),
    };
    checked.unwrap_err().message
}

#[test]
fn a_github_deployment_status_is_announced_from_a_webhook_and_from_the_run() {
    let options = options("octocat/example");
    let source = GitHubKind::checked(options.clone()).unwrap();
    assert_eq!(source.kinds(), [Kind::DEPLOYMENT]);
    let event = announced(
        &source,
        ("X-GitHub-Event", "deployment_status"),
        GITHUB_STATUS,
    );
    assert_eq!(
        event.identity().as_str(),
        "github.com/1296269/deployment/42/success"
    );
    assert_eq!(event.origin().unwrap().topics, ["octocat"]);
    assert_eq!(event.origin().unwrap().visibility, Visibility::Public);
    let ran = ci_deployment(
        (Forge::GitHub, &options),
        ("deployment_status", GITHUB_STATUS.as_bytes()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(ran.identity(), event.identity());
    assert_eq!(ran.origin(), event.origin());
    assert!(of_a_deployment(Forge::GitHub, "deployment_status"));
    assert_eq!(
        ci_deployment(
            (Forge::GitHub, &options),
            ("workflow_run", GITHUB_STATUS.as_bytes())
        )
        .unwrap(),
        None
    );
}

#[test]
fn a_deployment_made_is_announced_only_where_the_source_announces_each_state() {
    let finals = GitHubKind::checked(options("octocat/example")).unwrap();
    assert!(!finals.deployments_edited());
    assert_eq!(
        finals.hooked(&[("X-GitHub-Event", "deployment")], GITHUB_MADE.as_bytes()),
        Ok(Hooked::Nothing(
            "the deployment, in the state it reached, is not one the source's deployments announce"
        ))
    );
    let each = GitHubKind::checked(SourceOptions {
        deployments: Some(Deployments {
            announce: Some(DeploymentAnnounce::Each),
            ..Deployments::default()
        }),
        ..options("octocat/example")
    })
    .unwrap();
    assert!(each.deployments_edited());
    let made = announced(&each, ("X-GitHub-Event", "deployment"), GITHUB_MADE);
    assert_eq!(made.identity().as_str(), "github.com/1296269/deployment/43");
    assert_eq!(made.origin().unwrap().visibility, Visibility::Private);
    assert_eq!(
        made.attributes().get("state"),
        Some(&Attribute::Text("pending".to_owned()))
    );
}

#[test]
fn a_gitlab_deployment_hook_is_announced_as_its_deployment() {
    let source = GitLabKind::checked(SourceOptions {
        api: Some("http://10.126.0.2:3000/api/v4".to_owned()),
        ..options("root/test-deployment-webhooks")
    })
    .unwrap();
    let event = announced(&source, ("X-Gitlab-Event", "Deployment Hook"), GITLAB);
    assert_eq!(
        event.identity().as_str(),
        "10.126.0.2/30/deployment/15/success"
    );
    assert_eq!(event.origin().unwrap().visibility, Visibility::Private);
    assert_eq!(event.title(), "Deployment to staging succeeded");
}

#[test]
fn a_source_announcing_no_deployments_or_another_repository_s_announces_none() {
    let released = GitHubKind::checked(SourceOptions {
        repository: Some("octocat/example".to_owned()),
        ..SourceOptions::default()
    })
    .unwrap();
    assert_eq!(
        released.hooked(
            &[("X-GitHub-Event", "deployment_status")],
            GITHUB_STATUS.as_bytes()
        ),
        Ok(Hooked::Nothing(
            "the source announces no deployments of the repository"
        ))
    );
    let other = GitHubKind::checked(options("octocat/other")).unwrap();
    let error = other
        .hooked(
            &[("X-GitHub-Event", "deployment_status")],
            GITHUB_STATUS.as_bytes(),
        )
        .unwrap_err();
    assert!(error.contains("octocat/other"), "{error}");
}

#[test]
fn an_owner_s_deployment_is_announced_as_its_member_s() {
    let source = GitHubKind::checked(SourceOptions {
        owner: Some("octocat".to_owned()),
        signals: Some(vec![Signal::Deployment]),
        ..SourceOptions::default()
    })
    .unwrap();
    match source
        .hooked(
            &[("X-GitHub-Event", "deployment_status")],
            GITHUB_STATUS.as_bytes(),
        )
        .unwrap()
    {
        Hooked::Member { event, id, .. } => {
            assert_eq!(id, "1296269");
            assert_eq!(event.kind(), &Kind::DEPLOYMENT);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn forgejo_refuses_the_deployment_signal_and_deployments_are_checked_at_load() {
    assert_eq!(
        refused(Forge::Forgejo, options("forgejo/forgejo")),
        FORGEJO_UNDEPLOYED
    );
    let error = refused(
        Forge::GitHub,
        SourceOptions {
            repository: Some("octocat/example".to_owned()),
            deployments: Some(Deployments::default()),
            ..SourceOptions::default()
        },
    );
    assert!(error.contains("add \"deployment\" to signals"), "{error}");
    let error = refused(
        Forge::GitHub,
        SourceOptions {
            deployments: Some(Deployments {
                states: Some(Vec::new()),
                ..Deployments::default()
            }),
            ..options("octocat/example")
        },
    );
    assert!(error.contains("names nothing"), "{error}");
    let error = refused(
        Forge::GitLab,
        SourceOptions {
            deployments: Some(Deployments {
                states: Some(vec![DeploymentState::InProgress]),
                ..Deployments::default()
            }),
            ..options("a/b")
        },
    );
    assert!(
        error.contains("deployments.states names in_progress"),
        "{error}"
    );
    let error = refused(
        Forge::GitLab,
        SourceOptions {
            deployments: Some(Deployments {
                environments: vec!["[".to_owned()],
                ..Deployments::default()
            }),
            ..options("a/b")
        },
    );
    assert!(error.starts_with("deployments.environments: "), "{error}");
    assert!(
        GitHubKind::checked(SourceOptions {
            deployments: Some(Deployments {
                states: Some(vec![DeploymentState::Success, DeploymentState::Failure]),
                ..Deployments::default()
            }),
            ..options("octocat/example")
        })
        .is_ok()
    );
    assert!(
        GitLabKind::checked(SourceOptions {
            deployments: Some(Deployments {
                states: Some(vec![DeploymentState::InProgress]),
                announce: Some(DeploymentAnnounce::Each),
                ..Deployments::default()
            }),
            ..options("a/b")
        })
        .is_ok()
    );
}

proptest! {
    #[test]
    fn no_deployment_delivery_however_garbled_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let sources = [
            (GitHubKind::checked(options("a/b")).unwrap(), ("X-GitHub-Event", "deployment")),
            (GitHubKind::checked(options("a/b")).unwrap(), ("X-GitHub-Event", "deployment_status")),
            (GitLabKind::checked(options("a/b")).unwrap(), ("X-Gitlab-Event", "Deployment Hook")),
        ];
        for (source, header) in sources {
            let _ = source.hooked(&[header], &bytes);
        }
    }
}
