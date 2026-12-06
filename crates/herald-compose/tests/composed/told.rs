//! What a run did, in the words every driver says it.

use std::collections::BTreeSet;

use herald_compose::{Told, told};
use herald_config::Level;
use herald_core::{
    Asked, Chore, Command, DestinationName, Draft, Event, Identity, Key, Place, Printed, RouteId,
    Schedule, Signal, SourceName, Step, Visibility,
};
use herald_flows::{
    Announced, Answer, Chored, Did, FollowError, Followed, Fresh, Housekept, HousekeptSchedule,
    Interacted, Job, Outcome, Remembered, Stop, Sweep, Swept, Worked,
};

mod cut;
mod failed;

fn did(did: Did) -> Worked {
    Worked {
        did,
        unreleased: None,
    }
}

fn route() -> RouteId {
    RouteId::new("releases")
}

fn announced(outcome: Outcome) -> Announced {
    Announced {
        route: route(),
        outcome,
    }
}

fn swept(outcome: Sweep) -> Vec<Told> {
    told::polled(&Swept {
        source: SourceName::new("gate"),
        member: None,
        outcome,
    })
}

fn kept(outcome: Chored) -> HousekeptSchedule {
    HousekeptSchedule {
        schedule: Schedule {
            key: Key::derive(&route(), &Identity::new("1.0.0")),
            route: route(),
            thread: "9".to_owned(),
            chore: Chore::Archive,
            due: jiff::Timestamp::UNIX_EPOCH,
        },
        outcome,
    }
}

fn refused() -> Stop {
    Stop::Refused("no".to_owned())
}

fn limit() -> Stop {
    Stop::Limit("the run's time ran out".to_owned())
}

#[test]
fn an_owner_s_listing_says_who_joined_and_left_and_each_member_is_named() {
    let listed = |joined: &[&str], left: &[&str]| {
        swept(Sweep::Listed {
            members: 2,
            joined: joined.iter().map(|path| (*path).to_owned()).collect(),
            left: left.iter().map(|path| (*path).to_owned()).collect(),
        })
    };
    assert_eq!(listed(&[], &[]), ["gate: 2 members polled"]);
    assert_eq!(
        listed(&["o/a", "o/b"], &["o/c"]),
        ["gate: 2 members polled; joined: o/a, o/b; left: o/c"]
    );
    assert_eq!(
        told::polled(&Swept {
            source: SourceName::new("gate"),
            member: Some("o/a".to_owned()),
            outcome: Sweep::Unchanged,
        }),
        ["gate o/a: unchanged since the last poll"]
    );
}

#[test]
fn a_poll_says_what_it_found_and_what_became_of_its_cursor() {
    assert_eq!(
        swept(Sweep::Unchanged),
        ["gate: unchanged since the last poll"]
    );
    assert_eq!(
        swept(Sweep::Stopped(refused())),
        ["gate: stopped: no. The next poll asks again."]
    );
    assert_eq!(
        swept(Sweep::Missing("GitLab's project was not found".to_owned())),
        [
            "gate: GitLab's project was not found. The next poll reads it again, as missing = \"wait\" says."
        ]
    );
    assert_eq!(
        swept(Sweep::Refused("upstream".to_owned())),
        [
            "gate: took no new release of upstream this pull, as it keeps as many tombstones of its releases as peer_share lets it; the next pull reads them again"
        ]
    );
    assert_eq!(
        swept(Sweep::Ahead("upstream".to_owned())),
        ["gate: passed over an envelope of upstream whose proof was made too far ahead of now"]
    );
    assert_eq!(
        swept(Sweep::Unkept("the sqlite store refused it".to_owned())),
        [
            "gate: the installation token it reads with was minted but not kept, as the sqlite store refused it. This run reads with it; the next mints it again."
        ]
    );
    assert_eq!(
        swept(Sweep::Polled {
            first: false,
            begun: BTreeSet::new(),
            cut: false,
            found: 2,
            announced: Vec::new(),
            cursor: Remembered::Advanced,
            remembers: 5,
        }),
        ["gate: 2 found, 0 new", "gate: seen and remembered: 5"]
    );
    assert_eq!(
        swept(Sweep::Polled {
            first: false,
            begun: BTreeSet::from([Signal::PullRequest, Signal::Issue]),
            cut: false,
            found: 4,
            announced: Vec::new(),
            cursor: Remembered::Advanced,
            remembers: 9,
        }),
        [
            "gate: 4 found, 0 new; first poll of pull-request, issue, whose events are announced as backfill asks",
            "gate: seen and remembered: 9"
        ]
    );
    assert_eq!(
        swept(Sweep::Polled {
            first: true,
            begun: BTreeSet::new(),
            cut: false,
            found: 3,
            announced: Vec::new(),
            cursor: Remembered::Failed(refused()),
            remembers: 0,
        }),
        [
            "gate: first poll found 3; 0 announced, as backfill asks; the cursor stays where it was: no. The next poll offers them again",
            "gate: seen and remembered: 0"
        ]
    );
    let until: jiff::Timestamp = "2026-12-06T09:00:00Z".parse().unwrap();
    assert_eq!(
        swept(Sweep::Unpublished {
            until,
            cursor: Remembered::Advanced,
        }),
        [
            "gate: its package is not published yet; it waits for the first version until 2026-12-06T09:00:00Z, as unpublished = \"wait\" asks"
        ]
    );
    assert_eq!(
        swept(Sweep::Unpublished {
            until,
            cursor: Remembered::Failed(refused()),
        }),
        [
            "gate: its package is not published yet; it waits for the first version until 2026-12-06T09:00:00Z, as unpublished = \"wait\" asks; the cursor stays where it was: no"
        ]
    );
    assert_eq!(
        swept(Sweep::Polled {
            first: false,
            begun: BTreeSet::new(),
            cut: false,
            found: 3,
            announced: Vec::new(),
            cursor: Remembered::Limited(limit()),
            remembers: 2,
        }),
        [
            "gate: 3 found, 0 new; the run's limit came before every one was taken: the run's time ran out. The next poll offers the rest again",
            "gate: seen and remembered: 2"
        ]
    );
}

fn fresh(held: Option<jiff::Timestamp>) -> Fresh {
    let event = Event::normalise(Draft {
        identity: "gate/v1.0.0".to_owned(),
        kind: herald_core::Kind::RELEASE,
        project: "gate".to_owned(),
        title: "gate v1.0.0".to_owned(),
        body: String::new(),
        links: std::collections::BTreeMap::new(),
        attributes: herald_core::versioned("v1.0.0", false),
        occurred: jiff::Timestamp::UNIX_EPOCH,
    })
    .unwrap();
    let announced = if held.is_some() {
        Vec::new()
    } else {
        vec![announced(Outcome::Sent {
            steps: vec![Step::Post],
        })]
    };
    Fresh {
        event,
        announced,
        held,
    }
}

#[test]
fn a_private_event_is_named_as_private_unless_the_output_is_said_private() {
    let private = || {
        let mut fresh = fresh(None);
        fresh.event = fresh.event.seen_as(Visibility::Private);
        fresh
    };
    let polled = |outcome: Sweep, printed| {
        told::polled_as(
            &Swept {
                source: SourceName::new("gate"),
                member: None,
                outcome,
            },
            printed,
        )
    };
    let released = || Sweep::Released {
        announced: vec![private()],
        withheld: None,
    };
    let reported = || Sweep::Reported {
        pulls: 1,
        announced: vec![private()],
        cursor: Remembered::Advanced,
    };
    assert_eq!(
        told::polled(&Swept {
            source: SourceName::new("gate"),
            member: None,
            outcome: released(),
        }),
        ["gate (private): releases: announced (post)"]
    );
    assert_eq!(
        polled(released(), Printed::Withheld),
        ["gate (private): releases: announced (post)"]
    );
    for printed in [Printed::Configured, Printed::Asked] {
        assert_eq!(
            polled(released(), printed),
            ["gate v1.0.0: releases: announced (post)"]
        );
        assert_eq!(
            polled(reported(), printed)[1],
            "gate v1.0.0: releases: announced (post)"
        );
    }
    assert_eq!(
        polled(reported(), Printed::Withheld)[1],
        "gate (private): releases: announced (post)"
    );
}

#[test]
fn a_report_says_its_window_how_many_it_shows_and_where_its_cursor_stands() {
    let reported = |announced: Vec<Fresh>, cursor| {
        swept(Sweep::Reported {
            pulls: 3,
            announced,
            cursor,
        })
    };
    let lines = reported(vec![fresh(None)], Remembered::Advanced);
    assert_eq!(lines[0], "gate: gate/v1.0.0 reports 3 open pull requests");
    assert_eq!(lines.len(), 2);
    assert_eq!(
        reported(Vec::new(), Remembered::Kept),
        [
            "gate:  reports 3 open pull requests; a route stopped, so the next round reports the window again"
        ]
    );
    assert_eq!(
        reported(Vec::new(), Remembered::Failed(Stop::Store("no".to_owned()))),
        [
            "gate:  reports 3 open pull requests; the window is not remembered: no. The next round reports it again"
        ]
    );
    assert_eq!(
        reported(Vec::new(), Remembered::Limited(limit())),
        [
            "gate:  reports 3 open pull requests; the run's limit came first: the run's time ran out. The next round reports the window again"
        ]
    );
}

#[test]
fn a_poll_a_webhook_asked_for_says_what_it_found_and_one_left_undone_says_so() {
    let worked = told::worked(&did(Did::Polled(vec![Swept {
        source: SourceName::new("gate"),
        member: None,
        outcome: Sweep::Unchanged,
    }])));
    assert_eq!(worked, ["gate: unchanged since the last poll"]);
    let job = Job::Poll {
        source: SourceName::new("gate"),
        scheme: herald_core::Scheme {
            name: "github",
            signed: herald_core::Signed::Body {
                headers: &["X-Hub-Signature-256"],
                prefix: "sha256=",
            },
            key: herald_core::KeyForm::Bytes,
        },
        verified: herald_flows::Verified {
            delivery: Some("d1".to_owned()),
            signer: None,
        },
        relist: false,
    };
    assert_eq!(
        told::unworked(&job, &Ok(())),
        "herald stopped before it worked the poll of gate"
    );
    let Job::Poll {
        scheme, verified, ..
    } = job.clone()
    else {
        unreachable!()
    };
    let fanned = Job::Fanned {
        jobs: vec![job.clone(), job.clone()],
        scheme,
        verified: verified.clone(),
    };
    assert_eq!(
        told::unworked(&fanned, &Ok(())),
        "herald stopped before it worked the 2 jobs of one delivery"
    );
    let heard = Job::Each(vec![job.clone(), job.clone(), job]);
    assert_eq!(
        told::unworked(&heard, &Ok(())),
        "herald stopped before it worked the 3 jobs of one request"
    );
    assert_eq!(heard.delivery(), None);
    let pushed = Job::Pushed {
        source: SourceName::new("inbox"),
        event: None,
        withdrawn: None,
    };
    assert_eq!(
        told::unworked(&pushed, &Ok(())),
        "herald stopped before it worked what a peer pushed into inbox"
    );
    assert_eq!(pushed.delivery(), None);
    let each = |source: &str| {
        Did::Polled(vec![Swept {
            source: SourceName::new(source),
            member: None,
            outcome: Sweep::Unchanged,
        }])
    };
    assert_eq!(
        told::worked(&did(Did::Fanned(vec![each("gate"), each("mirror")]))),
        [
            "gate: unchanged since the last poll",
            "mirror: unchanged since the last poll"
        ]
    );
    let fold = Job::Fold {
        source: SourceName::new("gate"),
        folding: herald_core::Folding {
            repository: herald_core::RepositoryKey {
                host: "github.com".to_owned(),
                id: "1".to_owned(),
            },
            folded: Vec::new(),
        },
        scheme,
        verified,
    };
    assert_eq!(
        told::unworked(&fold, &Ok(())),
        "herald stopped before it worked the change to gate's kept pull requests"
    );
    assert!(fold.delivery().is_some());
    assert_eq!(
        told::worked(&did(Did::Folded(Ok(2)))),
        ["a webhook's change moved 2 kept pull requests"]
    );
    assert_eq!(
        told::worked(&did(Did::Folded(Err("the store is down".to_owned())))),
        ["a webhook's change could not be kept: the store is down"]
    );
    assert!(Did::Folded(Err(String::new())).stopped());
    assert!(!Did::Folded(Ok(0)).stopped());
}

#[test]
fn a_tag_held_for_its_release_and_one_let_go_say_so() {
    assert_eq!(
        swept(Sweep::Polled {
            first: false,
            begun: BTreeSet::new(),
            cut: false,
            found: 1,
            announced: vec![fresh(Some(jiff::Timestamp::UNIX_EPOCH))],
            cursor: Remembered::Advanced,
            remembers: 1,
        }),
        [
            "gate: 1 found, 1 new",
            "gate: seen and remembered: 1",
            "gate v1.0.0: held for its Release until 1970-01-01T00:00:00Z"
        ]
    );
    assert_eq!(
        swept(Sweep::Released {
            announced: Vec::new(),
            withheld: Some("it left".to_owned()),
        }),
        ["gate: a held tag was let go unannounced, as it left"]
    );
    let withdrawn = |outcome| {
        swept(Sweep::Withdrawn {
            identity: Identity::new("github.com/1/v1"),
            announced: vec![Announced {
                route: RouteId::new("releases"),
                outcome,
            }],
        })
    };
    assert_eq!(
        withdrawn(Outcome::Sent {
            steps: vec![Step::Delete(1), Step::Delete(0), Step::Deletes],
        }),
        [
            "gate: releases: withdrew github.com/1/v1 (deletion of chunk 1, deletion of the post, deletions to followers)"
        ]
    );
    assert_eq!(
        withdrawn(Outcome::Sent { steps: Vec::new() }),
        ["gate: releases: withdrew github.com/1/v1; nothing was left to delete"]
    );
    assert_eq!(
        withdrawn(Outcome::Skipped("kept".to_owned())),
        ["gate: withdrawing github.com/1/v1: releases: skipped, as kept; nothing sent"]
    );
}

#[test]
fn a_chore_says_what_became_of_its_thread() {
    assert_eq!(
        told::chored(&kept(Chored::Done)),
        "releases: thread 9 archived"
    );
    assert_eq!(
        told::kept(&Ok(Housekept {
            kept: vec![kept(Chored::Later(refused()))],
            skipped: vec!["deliveries/app/7.json".to_owned()],
            released: vec![Swept {
                source: SourceName::new("gate"),
                member: None,
                outcome: Sweep::Released {
                    announced: vec![fresh(None)],
                    withheld: None,
                },
            }],
        })),
        [
            "releases: thread 9 not archived yet: no. The next run tries again.",
            "the record deliveries/app/7.json could not be read and was skipped; fix or remove it",
            "gate v1.0.0: releases: announced (post)",
        ]
    );
    assert_eq!(
        told::kept(&Err(refused())),
        ["housekeeping stopped: no. The next round tries again."]
    );
}

#[test]
fn a_stop_says_why_and_steps_are_named() {
    assert_eq!(told::why(&Stop::Source("down".to_owned())), "down");
    assert_eq!(told::why(&Stop::Limit("near".to_owned())), "near");
    assert_eq!(told::why(&Stop::RateLimited("spent".to_owned())), "spent");
    assert_eq!(told::why(&Stop::Unread("unread".to_owned())), "unread");
    assert_eq!(told::why(&Stop::Offer("unkept".to_owned())), "unkept");
    assert_eq!(
        told::steps(&[
            Step::Post,
            Step::Chunk(2),
            Step::OpenThread,
            Step::Deliveries
        ]),
        "post, chunk 2, thread, deliveries to followers"
    );
    let edit = |part| Step::Edit {
        revision: "r2".to_owned(),
        part,
    };
    assert_eq!(
        told::steps(&[
            edit(0),
            edit(1),
            Step::Delete(2),
            Step::Rename("r2".to_owned()),
            Step::Updates("r2".to_owned())
        ]),
        "edit, edit of chunk 1, deletion of chunk 2, thread renamed, updates to followers"
    );
}

#[test]
fn a_refused_request_says_why() {
    assert_eq!(
        told::refused("the signature does not match"),
        "a request was refused: the signature does not match"
    );
}

#[test]
fn a_route_says_what_it_did_with_an_announcement() {
    assert_eq!(
        told::report(&announced(Outcome::Sent {
            steps: vec![Step::Post]
        })),
        "releases: announced (post)"
    );
    assert_eq!(
        told::report(&announced(Outcome::Stopped {
            landed: vec![Step::Post],
            remaining: Vec::new(),
            reason: refused(),
        })),
        "releases: stopped: no. Landed: post. The next run sends what remains: nothing."
    );
}

#[test]
fn a_route_sent_an_advisories_section_says_one_line_whatever_it_sent() {
    assert_eq!(
        told::report(&announced(Outcome::Sealed { stopped: false })),
        "releases: its private post is up to date; what it shows is not told"
    );
    assert_eq!(
        told::report(&announced(Outcome::Sealed { stopped: true })),
        "releases: stopped before its private post was up to date; why is not told. The next run sends what remains."
    );
}

#[test]
fn an_owner_s_webhook_withheld_says_why() {
    use herald_flows::Withheld;
    for (withheld, why) in [
        (
            Withheld::Unlisted,
            "the owner's last membership record does not name its repository",
        ),
        (Withheld::Left, "its repository left the owner's selection"),
        (
            Withheld::Unread("the store is down".to_owned()),
            "the owner's membership record could not be read: the store is down",
        ),
        (
            Withheld::Unnamed("no team".to_owned()),
            "its project template names none: no team",
        ),
        (
            Withheld::Collides("its project is the gate's".to_owned()),
            "its project is the gate's",
        ),
    ] {
        assert_eq!(
            told::worked(&did(Did::Withheld(withheld))),
            [format!("a webhook's release was not announced: {why}")]
        );
    }
}

#[test]
fn a_job_says_what_it_did() {
    assert_eq!(
        told::worked(&did(Did::Announced(vec![announced(
            Outcome::AlreadyAnnounced
        )]))),
        ["releases: already announced; nothing sent"]
    );
    assert_eq!(
        told::worked(&did(Did::Announced(vec![announced(Outcome::Unedited)]))),
        ["releases: an edit of nothing it announced; nothing sent"]
    );
    assert_eq!(
        told::worked(&did(Did::Announced(vec![announced(Outcome::Skipped(
            "the project Night names no actor".to_owned()
        ))]))),
        ["releases: skipped, as the project Night names no actor; nothing sent"]
    );
    assert_eq!(
        told::worked(&did(Did::Announced(vec![announced(Outcome::Gathered {
            key: "v1.2.0".to_owned(),
            due: "2026-11-17T12:30:00Z".parse().unwrap(),
        })]))),
        [
            "releases: gathered into the group v1.2.0, announced at 2026-11-17T12:30:00Z; nothing sent yet"
        ]
    );
    assert_eq!(
        told::worked(&did(Did::Followed(Ok(Followed::Undone {
            follower: "ana".to_owned(),
            actor: "gate".to_owned(),
        })))),
        ["gate: ana no longer follows it"]
    );
    assert_eq!(
        told::worked(&did(Did::Followed(Ok(Followed::Rejected {
            follower: "bo".to_owned(),
            actor: "gate".to_owned(),
            answered: herald_core::Sent::Landed(herald_core::Facts::default()),
        })))),
        ["gate: bo was turned away"]
    );
    assert_eq!(
        told::worked(&did(Did::Followed(Ok(Followed::Waiting {
            follower: "cy".to_owned(),
            actor: "gate".to_owned(),
        })))),
        ["gate: cy asks to follow it; approve or reject with `herald followers`"]
    );
    assert_eq!(
        told::worked(&did(Did::Followed(Err(FollowError::Store(
            "down".to_owned()
        )))))
        .len(),
        1
    );
    let asked = Asked {
        destination: DestinationName::new("chat"),
        place: Place::new("100"),
        user: "ana".to_owned(),
        command: Command::Latest,
        project: None,
        share: false,
        toggles: false,
        member: None,
    };
    let answer = Answer {
        said: "1.0.0".to_owned(),
        public: false,
        trouble: None,
        button: None,
    };
    assert_eq!(
        told::worked(&did(Did::Interacted(vec![Interacted {
            asked,
            answer,
            sent: Ok(()),
        }]))),
        ["chat: latest was answered in 100"]
    );
}

#[test]
fn a_delivery_that_could_not_be_released_is_said_after_what_its_job_did() {
    let worked = Worked {
        did: Did::Interacted(Vec::new()),
        unreleased: Some("its delivery could not be released: down".to_owned()),
    };
    assert_eq!(
        told::worked(&worked),
        [
            "its delivery could not be released: down; its sender's next delivery of it is refused until housekeeping forgets it"
        ]
    );
}

#[test]
fn a_job_left_undone_names_what_it_was_and_a_release_that_failed() {
    let event = herald_core::Event::normalise(herald_core::Draft {
        identity: "forge/gate/v1".to_owned(),
        kind: herald_core::Kind::RELEASE,
        project: "gate".to_owned(),
        attributes: herald_core::versioned("1.0.0".to_owned(), false),
        title: "gate".to_owned(),
        body: String::new(),
        links: std::collections::BTreeMap::new(),
        occurred: jiff::Timestamp::UNIX_EPOCH,
    })
    .unwrap();
    let verified = herald_flows::Verified {
        delivery: Some("d".to_owned()),
        signer: None,
    };
    let announcing = Job::App {
        app: "ci".to_owned(),
        event,
        verified: verified.clone(),
    };
    assert_eq!(
        told::unworked(&announcing, &Ok(())),
        "herald stopped before it worked the announcement of forge/gate/v1"
    );
    assert_eq!(
        told::unworked(
            &Job::Follow {
                verified,
                body: Vec::new()
            },
            &Err("its delivery could not be released: down".to_owned())
        ),
        "herald stopped before it worked an activity; its delivery could not be released: down"
    );
    assert_eq!(
        told::unworked(
            &Job::Interact {
                destination: herald_core::DestinationName::new("chat"),
                asked: Vec::new()
            },
            &Ok(())
        ),
        "herald stopped before it worked the commands given on chat"
    );
}

#[test]
fn the_steps_of_a_source_s_merge_queues_say_what_they_did_and_one_left_undone_says_so() {
    let scheme = herald_core::Scheme {
        name: "github",
        signed: herald_core::Signed::Body {
            headers: &["X-Hub-Signature-256"],
            prefix: "sha256=",
        },
        key: herald_core::KeyForm::Bytes,
    };
    let step = Job::Step {
        source: SourceName::new("gate"),
        scheme,
        verified: herald_flows::Verified {
            delivery: Some("d4".to_owned()),
            signer: None,
        },
    };
    assert_eq!(
        told::unworked(&step, &Ok(())),
        "herald stopped before it worked the steps of gate's merge queues"
    );
    let unread = herald_flows::MergeQueueRead {
        name: "app".to_owned(),
        repository: "o/r".to_owned(),
        branch: "main".to_owned(),
        runs: herald_core::merging::Runs::Herald,
        idle: Vec::new(),
        found: herald_flows::Found::Unread(None),
        cancels: herald_flows::Cancels::Read(Vec::new()),
    };
    assert_eq!(
        told::worked(&did(Did::Stepped(vec![unread]))),
        [
            "app:",
            "  not read; herald merge-queue --private prints why"
        ]
    );
}

fn levels(told: &[Told]) -> Vec<Level> {
    told.iter().map(|told| told.level).collect()
}

#[test]
fn a_poll_s_line_has_the_level_of_what_it_found() {
    let polled = |cursor| Sweep::Polled {
        first: false,
        begun: BTreeSet::new(),
        cut: false,
        found: 1,
        announced: Vec::new(),
        cursor,
        remembers: 1,
    };
    assert_eq!(
        levels(&swept(polled(Remembered::Advanced))),
        [Level::Info, Level::Debug]
    );
    for (outcome, level) in [
        (Sweep::Unchanged, Level::Info),
        (Sweep::Unkept("down".to_owned()), Level::Warn),
        (Sweep::Refused("upstream".to_owned()), Level::Warn),
        (Sweep::Ahead("upstream".to_owned()), Level::Warn),
        (Sweep::Stopped(refused()), Level::Error),
        (Sweep::Missing("not found".to_owned()), Level::Info),
        (
            Sweep::Unpublished {
                until: jiff::Timestamp::UNIX_EPOCH,
                cursor: Remembered::Advanced,
            },
            Level::Info,
        ),
        (
            Sweep::Unpublished {
                until: jiff::Timestamp::UNIX_EPOCH,
                cursor: Remembered::Failed(refused()),
            },
            Level::Error,
        ),
        (Sweep::Stopped(limit()), Level::Warn),
        (polled(Remembered::Advanced), Level::Info),
        (polled(Remembered::Kept), Level::Warn),
        (polled(Remembered::Limited(limit())), Level::Warn),
        (polled(Remembered::Failed(refused())), Level::Error),
        (
            Sweep::Listed {
                members: 1,
                joined: Vec::new(),
                left: Vec::new(),
            },
            Level::Info,
        ),
        (
            Sweep::Reported {
                pulls: 1,
                announced: Vec::new(),
                cursor: Remembered::Kept,
            },
            Level::Warn,
        ),
    ] {
        assert_eq!(levels(&swept(outcome)).first(), Some(&level));
    }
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

#[test]
fn an_announcement_and_a_chore_have_the_level_of_what_became_of_them() {
    for (outcome, level) in [
        (
            Outcome::Sent {
                steps: vec![Step::Post],
            },
            Level::Info,
        ),
        (Outcome::AlreadyAnnounced, Level::Info),
        (Outcome::Sealed { stopped: false }, Level::Info),
        (Outcome::Sealed { stopped: true }, Level::Error),
        (Outcome::Skipped("filtered".to_owned()), Level::Info),
        (
            Outcome::Stopped {
                landed: Vec::new(),
                remaining: vec![Step::Post],
                reason: refused(),
            },
            Level::Error,
        ),
        (
            Outcome::Stopped {
                landed: Vec::new(),
                remaining: vec![Step::Post],
                reason: limit(),
            },
            Level::Warn,
        ),
    ] {
        assert_eq!(told::report(&announced(outcome.clone())).level, level);
        assert_eq!(
            told::withdrew(&Identity::new("1.0.0"), &announced(outcome)).level,
            level
        );
    }
    assert_eq!(
        [
            told::chored(&kept(Chored::Done)).level,
            told::chored(&kept(Chored::Dropped("gone".to_owned()))).level,
            told::chored(&kept(Chored::Later(refused()))).level,
        ],
        [Level::Info, Level::Warn, Level::Error]
    );
}

#[test]
fn a_job_s_lines_have_the_level_of_what_it_did() {
    assert_eq!(told::refused("unsigned").level, Level::Warn);
    assert_eq!(told::skipped("a/b").level, Level::Warn);
    assert_eq!(levels(&told::kept(&Err(refused()))), [Level::Error]);
    assert_eq!(
        levels(&told::worked(&did(Did::Folded(Err("down".to_owned()))))),
        [Level::Error]
    );
    assert_eq!(
        levels(&told::worked(&did(Did::Folded(Ok(1))))),
        [Level::Info]
    );
    assert_eq!(
        levels(&told::worked(&did(Did::Followed(Ok(Followed::Ignored(
            "unsigned".to_owned()
        )))))),
        [Level::Warn]
    );
    assert_eq!(
        levels(&told::worked(&did(Did::Followed(Err(FollowError::Store(
            "down".to_owned()
        )))))),
        [Level::Error]
    );
    assert_eq!(
        levels(&told::worked(&did(Did::Followed(Ok(Followed::Undone {
            follower: "ana".to_owned(),
            actor: "gate".to_owned(),
        }))))),
        [Level::Info]
    );
    let unreleased = Worked {
        did: Did::Interacted(Vec::new()),
        unreleased: Some("down".to_owned()),
    };
    assert_eq!(levels(&told::worked(&unreleased)), [Level::Warn]);
    let asked = Asked {
        destination: DestinationName::new("chat"),
        place: Place::new("100"),
        user: "ana".to_owned(),
        command: Command::Latest,
        project: None,
        share: false,
        toggles: false,
        member: None,
    };
    let answer = |trouble: Option<&str>| Answer {
        said: "1.0.0".to_owned(),
        public: false,
        trouble: trouble.map(ToOwned::to_owned),
        button: None,
    };
    let interacted = [
        (Some("down"), Ok(())),
        (None, Err("unsent".to_owned())),
        (None, Ok(())),
    ]
    .map(|(trouble, sent)| Interacted {
        asked: asked.clone(),
        answer: answer(trouble),
        sent,
    });
    assert_eq!(
        levels(&told::worked(&did(Did::Interacted(interacted.to_vec())))),
        [Level::Error, Level::Error, Level::Info]
    );
}

#[test]
fn a_press_says_where_it_was_answered_or_why_it_was_not() {
    let pressed = herald_core::Pressed {
        destination: DestinationName::new("chat"),
        workspace: Some("T1".to_owned()),
        place: Place::new("100"),
        message: "1.2".to_owned(),
        user: "ana".to_owned(),
        button: herald_core::OfferButton {
            verb: herald_core::Verb::Review,
            id: herald_core::OfferId::drawn([1; herald_core::OFFER_BYTES]),
            stage: herald_core::Stage::Pressed,
        },
    };
    let pressing = |trouble: Option<&str>, sent: Result<(), String>| {
        told::worked(&did(Did::Pressed(Box::new(herald_flows::Pressing {
            pressed: pressed.clone(),
            answer: Answer {
                said: "Review it.".to_owned(),
                public: false,
                trouble: trouble.map(str::to_owned),
                button: None,
            },
            sent,
        }))))
    };
    let answered = pressing(None, Ok(()));
    assert_eq!(answered, ["chat: a press of review was answered in 100"]);
    assert_eq!(levels(&answered), [Level::Info]);
    let troubled = pressing(Some("down"), Ok(()));
    assert_eq!(
        troubled,
        ["chat: a press of review could not be answered: down"]
    );
    assert_eq!(levels(&troubled), [Level::Error]);
    let unsent = pressing(None, Err("refused".to_owned()));
    assert_eq!(
        unsent,
        ["chat: the answer to a press of review could not be sent: refused"]
    );
    assert_eq!(levels(&unsent), [Level::Error]);
    assert_eq!(
        told::unworked(
            &Job::Press {
                pressed: Box::new(pressed),
                replying: herald_kinds::Replying::new(()),
            },
            &Ok(())
        ),
        "herald stopped before it worked a press on chat"
    );
}
