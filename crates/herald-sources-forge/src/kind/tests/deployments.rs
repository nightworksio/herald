//! What doctor says of a source announcing deployments.

use super::*;
use crate::{DeploymentAnnounce, Deployments};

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
