use std::collections::BTreeSet;

use herald_compose::{Told, told};
use herald_core::Identity;
use herald_flows::{Remembered, Stop, Sweep};

use super::{refused, swept};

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

#[test]
fn a_failed_poll_says_how_many_in_a_row_failed_and_whether_the_run_fails() {
    let failed = |polls| Sweep::Failed {
        sweep: Box::new(Sweep::Stopped(refused())),
        polls,
        most: 3,
    };
    let warned = swept(failed(Ok(1)));
    assert_eq!(
        warned,
        [Told::warn(
            "gate: stopped: no. The next poll asks again. 1 of its polls in a row failed; the run fails once 3 do."
        )]
    );
    assert_eq!(
        swept(failed(Ok(3))),
        [Told::error(
            "gate: stopped: no. The next poll asks again. 3 of its polls in a row failed, as many as [run] failing_polls lets, so the run fails."
        )]
    );
    assert_eq!(
        swept(failed(Err("the store could not be reached".to_owned()))),
        [Told::error(
            "gate: stopped: no. The next poll asks again. How many of its polls in a row failed is not known, as the store could not be reached, so the run fails."
        )]
    );
    let polled = Sweep::Failed {
        sweep: Box::new(Sweep::Polled {
            first: false,
            begun: BTreeSet::new(),
            cut: false,
            found: 2,
            announced: Vec::new(),
            cursor: Remembered::Failed(refused()),
            remembers: 5,
        }),
        polls: Ok(2),
        most: 3,
    };
    assert_eq!(
        swept(polled),
        [
            Told::warn(
                "gate: 2 found, 0 new; the cursor stays where it was: no. The next poll offers them again. 2 of its polls in a row failed; the run fails once 3 do."
            ),
            Told::debug("gate: seen and remembered: 5"),
        ]
    );
}
