//! A source announcing deployments: what a deployment delivered to it
//! makes, and what doctor says of it.

use super::*;
use crate::{DeploymentAnnounce, Deployments};

const GITHUB_STATUS: &str =
    include_str!("../../../fixtures/github/deployment-status-event.reference.json");

#[test]
fn a_deployment_delivered_to_a_source_announcing_deployments_of_its_repository_is_its_event() {
    let source = signalled(Forge::GitHub, "octocat/example", true, Signal::Deployment);
    let Ok(Hooked::Event(event)) = source.hooked(
        &[("X-GitHub-Event", "deployment_status")],
        GITHUB_STATUS.as_bytes(),
    ) else {
        panic!("not an event");
    };
    assert_eq!(
        event.identity().as_str(),
        "github.com/1296269/deployment/42/success"
    );
}

#[test]
fn doctor_says_how_deployments_come_and_what_each_forge_leaves_out() {
    let noted = |source: &ForgeSource| -> Vec<&'static str> {
        source
            .notes()
            .into_iter()
            .filter(|note| {
                [
                    DEPLOYMENTS_HOOKED,
                    GITHUB_DEPLOYMENTS,
                    GITLAB_DEPLOYMENTS,
                    DEPLOYMENTS_EDITED,
                ]
                .contains(note)
            })
            .collect()
    };
    for webhook in [false, true] {
        assert_eq!(
            noted(&signalled(
                Forge::GitHub,
                "o/r",
                webhook,
                Signal::Deployment
            )),
            [DEPLOYMENTS_HOOKED, GITHUB_DEPLOYMENTS]
        );
        assert_eq!(
            noted(&signalled(
                Forge::GitLab,
                "group/web",
                webhook,
                Signal::Deployment
            )),
            [DEPLOYMENTS_HOOKED, GITLAB_DEPLOYMENTS]
        );
    }
    assert_eq!(
        noted(&signalled(Forge::GitHub, "o/r", true, Signal::Release)),
        Vec::<&str>::new()
    );
    let mut each = signalled(Forge::GitLab, "group/web", true, Signal::Deployment);
    each.options.deployments = Some(Deployments {
        announce: Some(DeploymentAnnounce::Each),
        ..Deployments::default()
    });
    assert_eq!(
        noted(&each),
        [DEPLOYMENTS_HOOKED, GITLAB_DEPLOYMENTS, DEPLOYMENTS_EDITED]
    );
}
