use herald_compose::Told;
use herald_core::Identity;
use herald_flows::Sweep;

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
