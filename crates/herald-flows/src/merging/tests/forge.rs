//! What keeps a queue the forge runs from handing a pull request over: a
//! forge queue herald cannot hand to, or one merging by another method; and
//! how the forge's queue is read for cancels.

use super::*;

#[test]
fn a_forge_s_queue_herald_cannot_hand_to_or_merging_by_another_method_takes_no_step() {
    let started = started();
    let store = FakeStore::default();
    let personal = Branched {
        queued: herald_kinds::Queued {
            unhanded: Some("GitHub has none here".to_owned()),
            ..herald_kinds::Queued::default()
        },
        ..base()
    };
    assert_eq!(
        idle(&started, (&personal, None, Applier::Command), Some(&store)),
        [format!("GitHub has none here{}", branch::UNSTARTED)]
    );
    let squashing = |method| Branched {
        queue: Some(true),
        queued: herald_kinds::Queued {
            method: Some(method),
            ..herald_kinds::Queued::default()
        },
        ..base()
    };
    assert_eq!(
        idle(
            &started,
            (&squashing(Method::Squash), None, Applier::Command),
            Some(&store)
        ),
        Vec::<String>::new()
    );
    let merged = idle(
        &started,
        (&squashing(Method::Merge), None, Applier::Command),
        Some(&store),
    );
    assert_eq!(merged.len(), 1);
    assert!(merged[0].contains("merges by \"merge\""), "{merged:?}");
    assert!(merged[0].ends_with("give method = \"merge\""), "{merged:?}");
    let mut repository = started.clone();
    repository.method = Some(Method::Repository);
    let one = |allowed: Vec<Method>| herald_kinds::Methods {
        allowed,
        whole: true,
    };
    let allows = |methods| {
        idle(
            &repository,
            (&squashing(Method::Squash), Some(&methods), Applier::Command),
            Some(&store),
        )
    };
    assert_eq!(allows(one(vec![Method::Squash])), Vec::<String>::new());
    assert_eq!(allows(one(vec![Method::Rebase])).len(), 1);
    assert_eq!(
        allows(one(vec![Method::Rebase, Method::Squash])),
        Vec::<String>::new()
    );
    assert_eq!(
        idle(
            &repository,
            (&squashing(Method::Rebase), None, Applier::Command),
            Some(&store)
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_repository_method_is_held_to_the_forge_queue_s_own_where_the_methods_are_read() {
    let mut repository = started();
    repository.method = Some(Method::Repository);
    let squashing = |method: Option<Method>| Branched {
        queue: Some(true),
        queued: herald_kinds::Queued {
            method,
            ..herald_kinds::Queued::default()
        },
        ..base()
    };
    let idled = |queue: &MergeQueue, branched: Branched, allowed: Option<Vec<Method>>| {
        let reader = Fixed {
            methods: allowed.map(|allowed| herald_kinds::Methods {
                allowed,
                whole: true,
            }),
            ..Fixed::listing(Some(branched), Some(Vec::new()))
        };
        let http = ScriptedHttp::new(Vec::new());
        let store = FakeStore::default();
        let asked = (("app-main", queue), Some(&store), (false, Applier::Command));
        match pollster::block_on(found((&reader, &http), asked, Printed::Configured, now())) {
            Reading::Due(due) => (due.idle, reader.methods_read.load(Ordering::Relaxed)),
            Reading::Done(found) => panic!("{found:?}"),
        }
    };
    let squash = Some(Method::Squash);
    let held = |allowed| idled(&repository, squashing(squash), allowed);
    assert_eq!(held(Some(vec![Method::Squash])), (Vec::new(), 1));
    let (rebasing, _) = held(Some(vec![Method::Rebase]));
    assert_eq!(rebasing.len(), 1);
    assert!(
        rebasing[0].ends_with("give method = \"squash\""),
        "{rebasing:?}"
    );
    assert_eq!(held(None), (Vec::new(), 1));
    let mut own = repository.clone();
    own.runs = Runs::Herald;
    let allowed = Some(vec![Method::Rebase]);
    for (queue, branched) in [
        (&own, squashing(squash)),
        (&started(), squashing(squash)),
        (&repository, squashing(None)),
    ] {
        assert_eq!(
            idled(queue, branched, allowed.clone()),
            (Vec::new(), 0),
            "{queue:?}"
        );
    }
}

#[test]
fn herald_s_own_queue_takes_no_step_where_the_forge_merges_only_through_its_queue() {
    let store = FakeStore::default();
    let mut own = started();
    own.runs = Runs::Herald;
    let only = |only| Branched {
        queue: Some(true),
        queued: herald_kinds::Queued {
            only,
            ..herald_kinds::Queued::default()
        },
        ..base()
    };
    let idled = idle(&own, (&only(true), None, Applier::Command), Some(&store));
    assert_eq!(idled.len(), 1);
    assert!(
        idled[0].starts_with(
            "the forge lets a pull request merge into the branch only through its own merge queue"
        ),
        "{idled:?}"
    );
    assert!(idled[0].ends_with("give runs = \"forge\" to hand each pull request to it"));
    assert_eq!(
        idle(&own, (&only(false), None, Applier::Command), Some(&store)),
        Vec::<String>::new()
    );
}

#[test]
fn only_a_queue_the_forge_runs_reads_the_forge_s_queue_for_cancels() {
    let mut reader = Fixed::listing(Some(base()), Some(Vec::new()));
    let mut partial = taken_back(Some(Permission::Write));
    partial.whole = false;
    reader.taken = Some(vec![partial]);
    let http = ScriptedHttp::new(Vec::new());
    let cancels = |runs: Runs| {
        let asked = (
            ("app-main", &queue(runs)),
            None::<&FakeStore>,
            (false, Applier::Command),
        );
        match pollster::block_on(found((&reader, &http), asked, Printed::Asked, now())) {
            Reading::Due(due) => due.cancels.unwrap().len(),
            Reading::Done(found) => panic!("{found:?}"),
        }
    };
    assert_eq!(cancels(Runs::Forge), 1);
    assert_eq!(cancels(Runs::Herald), 0);
}

#[test]
fn a_failed_read_of_the_forge_s_queue_leaves_the_entries_judged() {
    let mut reader = Fixed::listing(Some(base()), Some(vec![entry(1, ("h1", "h1"), true)]));
    reader.taken = None;
    let http = ScriptedHttp::new(Vec::new());
    let queue = queue(Runs::Forge);
    let asked = (
        ("app-main", &queue),
        None::<&FakeStore>,
        (false, Applier::Command),
    );
    let Reading::Due(due) =
        pollster::block_on(found((&reader, &http), asked, Printed::Asked, now()))
    else {
        panic!("the entries were not read");
    };
    assert_eq!(due.judged.len(), 1);
    assert!(due.cancels.is_err());
}
