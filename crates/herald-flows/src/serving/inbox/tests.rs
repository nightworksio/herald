use std::num::NonZeroU32;

use herald_core::{Per, Rate, Refusals, Window};
use jiff::Timestamp;

use super::{Counted, taken};

fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

fn two_a_minute() -> Rate {
    Rate::new(NonZeroU32::new(2).unwrap(), Per::Minute)
}

#[test]
fn a_window_opens_at_its_first_request_and_says_once_that_it_is_past_the_rate() {
    let (one, counted) = taken(Window::default(), two_a_minute(), at(100));
    assert_eq!(counted, Counted::Within);
    assert_eq!(
        one,
        Window {
            start: at(100),
            count: 1,
            ..Window::default()
        }
    );
    let (two, counted) = taken(one, two_a_minute(), at(159));
    assert_eq!((two.count, counted), (2, Counted::Within));
    let (past, counted) = taken(two, two_a_minute(), at(159));
    assert_eq!(counted, Counted::FirstPast);
    assert_eq!(past, Window { past: true, ..two });
    let (again, counted) = taken(past, two_a_minute(), at(159));
    assert_eq!((again, counted), (past, Counted::Past));
    let (next, counted) = taken(past, two_a_minute(), at(160));
    assert_eq!(counted, Counted::Within);
    assert_eq!(
        next,
        Window {
            start: at(160),
            count: 1,
            ..Window::default()
        }
    );
}

#[test]
fn a_window_keeps_its_refusals_and_hold_and_reads_a_count_past_the_rate_as_past_it() {
    let held = Window {
        start: at(100),
        count: 9,
        refused: Some(Refusals {
            start: at(100),
            count: 1,
        }),
        held: Some(at(500)),
        ..Window::default()
    };
    let (past, counted) = taken(held, two_a_minute(), at(101));
    assert_eq!(counted, Counted::FirstPast);
    assert_eq!((past.refused, past.held), (held.refused, held.held));
    let (reopened, counted) = taken(held, two_a_minute(), at(400));
    assert_eq!(counted, Counted::Within);
    assert_eq!((reopened.refused, reopened.held), (held.refused, held.held));
}
