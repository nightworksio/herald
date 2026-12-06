use herald_core::{RouteId, Step};
use jiff::{SignedDuration, Timestamp};

use super::*;

fn of(outcome: Outcome) -> Routed {
    routed(&Announced {
        route: RouteId::new("chat"),
        outcome,
    })
}

#[test]
fn each_outcome_is_kept_by_its_kind_and_the_steps_it_landed() {
    let at = Timestamp::UNIX_EPOCH;
    let stopped = Outcome::Stopped {
        landed: vec![Step::Post, Step::Pin],
        remaining: vec![Step::Unpin],
        reason: Stop::Refused("a reason the destination gave".to_owned()),
    };
    let long = "é".repeat(Audited::NAMED_MOST);
    for (outcome, routing, steps) in [
        (
            Outcome::Sent {
                steps: vec![Step::Post],
            },
            Routing::Sent,
            1,
        ),
        (Outcome::AlreadyAnnounced, Routing::Already, 0),
        (Outcome::Unedited, Routing::Unedited, 0),
        (
            Outcome::Skipped(long.clone()),
            Routing::Skipped {
                why: Audited::named(&long),
            },
            0,
        ),
        (
            Outcome::Gathered {
                key: "a group".to_owned(),
                due: at,
            },
            Routing::Gathered { due: at },
            0,
        ),
        (
            Outcome::Held {
                by: "r1".to_owned(),
                until: at,
            },
            Routing::Held { until: at },
            0,
        ),
        (
            Outcome::Quieted {
                until: at,
                told: "08:00 UTC".to_owned(),
            },
            Routing::Quieted { until: at },
            0,
        ),
        (
            Outcome::Sealed { stopped: true },
            Routing::Sealed { stopped: true },
            0,
        ),
        (
            stopped,
            Routing::Stopped {
                reason: Halted::Refused,
            },
            2,
        ),
    ] {
        assert_eq!(
            of(outcome),
            Routed {
                route: "chat".to_owned(),
                outcome: routing,
                steps,
            }
        );
    }
    assert!(Audited::named(&long).len() <= Audited::NAMED_MOST);
}

#[test]
fn a_stop_is_kept_by_its_kind_alone() {
    let said = || "what was said".to_owned();
    for (stop, halted_as) in [
        (Stop::RetryAfter(SignedDuration::ZERO), Halted::RetryAfter),
        (Stop::Refused(said()), Halted::Refused),
        (Stop::Unreachable(said()), Halted::Unreachable),
        (Stop::Unread(said()), Halted::Unread),
        (Stop::Store(said()), Halted::Store),
        (Stop::Template(said()), Halted::Template),
        (Stop::Marker(said()), Halted::Marker),
        (Stop::Offer(said()), Halted::Offer),
        (Stop::Proof(said()), Halted::Proof),
        (Stop::Source(said()), Halted::Source),
        (Stop::Denied(401, said()), Halted::Source),
        (Stop::RateLimited(said()), Halted::RateLimited),
        (Stop::Limit(said()), Halted::Limit),
    ] {
        assert_eq!(halted(&stop), halted_as);
    }
}

#[test]
fn what_is_missed_is_heard_by_every_clone_once_its_first_reason_alone() {
    let missed = Missed::default();
    let heard = missed.clone();
    assert_eq!(heard.taken(), None);
    missed.missed("first".to_owned());
    missed.missed("second".to_owned());
    assert_eq!(heard.taken().as_deref(), Some("first"));
    assert_eq!(missed.taken(), None);
}
