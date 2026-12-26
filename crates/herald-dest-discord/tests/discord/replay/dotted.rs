//! A channel that is no single path segment, `..` read from a config no
//! check passed: every step and read back is refused before a request
//! (ADR-0067).

use herald_core::{Sent, Step};
use herald_testing::sample::{announcement, marker};
use herald_testing::{Fixture, Replay};

use super::{bot, delivery, pinned, read_back, replacing, unpin};

const DOTTED: &str = "the Discord id in the request's path is empty or a dot segment, which names nothing in a URL path, so this step is not taken";

#[test]
fn a_dotted_channel_is_read_back_unpinned_or_crossposted_never() {
    let dotted = bot("..", false);
    let nothing = Replay::of(Fixture::default());
    assert_eq!(
        read_back(&dotted, &nothing, &marker())
            .unwrap_err()
            .to_string(),
        format!("the destination's posts could not be read: {DOTTED}")
    );
    assert_eq!(
        unpin(&bot("..", false), &nothing, &announcement(), &pinned()),
        Sent::Refused(DOTTED.to_owned())
    );
    assert_eq!(
        unpin(
            &dotted,
            &nothing,
            &replacing("1566200000000000008"),
            &pinned()
        ),
        Sent::Refused(DOTTED.to_owned())
    );
    assert_eq!(
        dotted
            .request(&Step::Crosspost, &announcement(), &delivery(), &pinned())
            .unwrap_err()
            .to_string(),
        DOTTED
    );
    nothing.finish().unwrap();
}
