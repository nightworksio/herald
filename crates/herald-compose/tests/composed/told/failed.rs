use herald_compose::{Told, told};
use herald_core::Identity;
use herald_flows::{Stop, Sweep};

use super::swept;

#[test]
fn a_failed_sweep_that_says_nothing_alone_still_says_how_many_polls_failed() {
    let failed = Sweep::Failed {
        sweep: Box::new(Sweep::Withdrawn {
            identity: Identity::new("v1"),
            announced: Vec::new(),
        }),
        polls: Ok(1),
        most: 3,
    };
    assert_eq!(
        swept(failed),
        [Told::warn(
            "gate: 1 of its polls in a row failed; the run fails once 3 do."
        )]
    );
}

#[test]
fn a_poll_its_forge_refused_for_good_fails_the_run_at_once_however_few_failed() {
    let denied = Sweep::Failed {
        sweep: Box::new(Sweep::Stopped(Stop::Denied(
            404,
            "GitHub's repository was answered with 404".to_owned(),
        ))),
        polls: Ok(1),
        most: 3,
    };
    assert!(denied.fails_the_run());
    assert_eq!(
        swept(denied),
        [Told::error(
            "gate: stopped: GitHub's repository was answered with 404. The next poll asks again. A later poll is refused the same way until the config or its token changes, so the run fails at once."
        )]
    );
    assert_eq!(
        told::why(&Stop::Denied(401, "refused".to_owned())),
        "refused"
    );
}
