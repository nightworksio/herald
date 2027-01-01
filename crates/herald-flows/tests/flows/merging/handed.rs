//! `herald merge-queue --apply` hands each pull request due to the forge's
//! queue once, with the queue's own write credential alone, after reading
//! it again right before the call and recording the step first.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use herald_config::Uses;
use herald_core::Printed;
use herald_core::merging::{GestureKey, GestureRecord, HandOff, HandedOff};
use herald_flows::{
    Budget, Cancels, Connected, Found, GONE, Handing, MergeQueueRead, Next, Ports, RACED, SERVED,
    Took, UNSEPARATED, merge_apply, merge_queues, prepare,
};
use herald_ports::{Actions as _, Base};
use herald_testing::{FakeClock, FakeMacs, FakeSecrets};
use lunarlight_clock::Timer;
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use serde_json::{Value, json};

use crate::harness::{Failing, Fault, NOON, config, healthy, secrets};

mod chatted;
mod elsewhere;
mod owned;
mod served;

const QUEUE: &str = r#"[sources.app]
kind = "github"
repository = "o/r"
token = { secret = "HERALD_READ" }
[merge_queues.app]
source = "app"
branch = "main"
method = "squash"
write = { token = { secret = "HERALD_MERGE" } }
"#;

/// The secrets of [`QUEUE`], its write credential one no header carries.
fn uncarried() -> FakeSecrets {
    secrets()
        .with("HERALD_READ", "read-value")
        .with("HERALD_MERGE", "write\nvalue")
}

/// The head a push replaced.
const PUSHED_OVER: &str = "6666666666666666666666666666666666666666";
/// The head of the pull request.
const HEAD: &str = "7777777777777777777777777777777777777777";
/// The head after another push, or after an update.
const NEW_HEAD: &str = "8888888888888888888888888888888888888888";
/// The head of the base branch.
const BASE: &str = "b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";
const RULES: &str = "GET https://api.github.com/repos/o/r/rules/branches/main?per_page=100";
/// A head of neither.
const OTHER_HEAD: &str = "9999999999999999999999999999999999999999";
const GITHUB_API: &str = "https://api.github.com";
const GRAPHQL: &str = "POST https://api.github.com/graphql";
const IN_QUEUE: &str = "POST https://api.github.com/graphql mergeQueue";
const QUEUED: &str = "POST https://api.github.com/graphql isInMergeQueue";
const PULL: &str = "GET https://api.github.com/repos/o/r/pulls/7";
const EVENTS: &str = "GET https://api.github.com/repos/o/r/issues/7/events?per_page=100";
const PERMISSION: &str = "GET https://api.github.com/repos/o/r/collaborators/w/permission";

/// A forge answering each request by its method and URL, with the next of
/// its answers to it, the last one standing; and each request it was sent.
/// A request a forge was sent: its line, its headers' values and its body.
type Sent = (String, Vec<String>, Value);

#[derive(Debug, Clone, Default)]
struct Forge {
    answers: Arc<Mutex<BTreeMap<String, VecDeque<Response>>>>,
    sent: Arc<Mutex<Vec<Sent>>>,
    made: Arc<AtomicUsize>,
}

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

impl Forge {
    fn answering(self, line: &str, answers: &[Response]) -> Self {
        self.answers
            .lock()
            .unwrap()
            .insert(line.to_owned(), answers.iter().cloned().collect());
        self
    }

    /// The branch's rules, as Lunarlight's read of what the branch requires
    /// and herald's own of whether they are whole both ask for them.
    fn ruled(self, rules: &Value) -> Self {
        let rules = [answer(200, rules)];
        self.answering(RULES, &rules)
            .answering(&format!("{RULES}&page=1"), &rules)
    }

    /// Each request sent, as its line.
    fn lines(&self) -> Vec<String> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .map(|(line, ..)| line.clone())
            .collect()
    }

    /// Each request whose headers carry `value`, as its line.
    fn carrying(&self, value: &str) -> Vec<String> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, headers, _)| headers.iter().any(|header| header.contains(value)))
            .map(|(line, ..)| line.clone())
            .collect()
    }

    /// The body of each request sent to `line`.
    fn bodies(&self, line: &str) -> Vec<Value> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|(sent, ..)| sent == line)
            .map(|(.., body)| body.clone())
            .collect()
    }
}

/// The line a pause of `duration` is kept as among the requests sent.
fn paused(duration: std::time::Duration) -> String {
    format!("PAUSE {}ms", duration.as_millis())
}

impl Timer for Forge {
    async fn sleep(&self, duration: std::time::Duration) {
        let line = paused(duration);
        self.sent
            .lock()
            .unwrap()
            .push((line, Vec::new(), Value::Null));
    }
}

impl Http for Forge {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let mut line = format!(
            "{} {}",
            request.method.as_str(),
            request.url.expose().as_str()
        );
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        if body["query"]
            .as_str()
            .is_some_and(|query| query.contains("mergeQueue(branch"))
        {
            line = IN_QUEUE.to_owned();
        } else if body["query"]
            .as_str()
            .is_some_and(|query| query.contains("isInMergeQueue"))
        {
            line = QUEUED.to_owned();
        }
        let headers = request
            .headers
            .iter()
            .map(|(_, value)| value.expose().to_string())
            .collect();
        self.made.fetch_add(1, Ordering::Relaxed);
        self.sent
            .lock()
            .unwrap()
            .push((line.clone(), headers, body));
        let mut answers = self.answers.lock().unwrap();
        let Some(queued) = answers.get_mut(&line) else {
            return Ok(answer(404, &json!({})));
        };
        if queued.len() > 1 {
            return Ok(queued.pop_front().unwrap());
        }
        queued.front().cloned().ok_or(herald_testing::late())
    }
}

/// `whole` with each member of `changed` in place of its own.
fn with(mut whole: Value, changed: &Value) -> Value {
    for (name, value) in changed.as_object().unwrap() {
        whole[name] = value.clone();
    }
    whole
}

/// The repository `o/r`, as GitHub and Forgejo describe it, with the
/// members `changed` says.
fn repository(changed: &Value) -> Value {
    with(
        json!({
            "id": 1, "name": "r", "full_name": "o/r", "html_url": "https://github.com/o/r",
            "private": false, "owner": { "login": "o", "id": 2, "type": "Organization" }
        }),
        changed,
    )
}

/// A push GitHub's activity lists: the head it moved from, and when.
fn push(before: &str, at: &str) -> Value {
    json!({ "id": 1, "before": before, "after": OTHER_HEAD, "ref": "refs/heads/topic", "timestamp": at, "activity_type": "push" })
}

fn pull(head: &str, labels: &[&str]) -> Value {
    json!({
        "id": 1007, "title": "", "created_at": "2026-11-01T09:00:00Z", "updated_at": "2026-11-01T09:00:00Z",
        "number": 7, "html_url": "https://github.com/o/r/pull/7", "node_id": "PR_7",
        "state": "open", "draft": false, "base": { "ref": "main" },
        "head": { "sha": head, "ref": "topic", "repo": { "full_name": "fork/r" } },
        "user": { "login": "author", "id": 1 },
        "labels": labels.iter().map(|name| json!({ "name": name })).collect::<Vec<_>>()
    })
}

fn labeled() -> Value {
    label("labeled", 501, "11:00")
}

fn label(event: &str, id: u64, at: &str) -> Value {
    json!({ "id": id, "event": event, "actor": { "login": "w", "id": 2 },
        "created_at": format!("2026-11-01T{at}:00Z"), "label": { "name": "herald:merge" } })
}

fn writer(push: bool) -> Response {
    answer(
        200,
        &json!({
            "permission": if push { "write" } else { "read" },
            "role_name": if push { "write" } else { "read" },
            "user": { "login": "w", "id": 2, "permissions": { "pull": true, "push": push } }
        }),
    )
}

const ENQUEUED: &str = r#"{"data":{"enqueuePullRequest":{"mergeQueueEntry":{"id":"MQE_1"}}}}"#;

fn queued(is: bool) -> Response {
    answer(
        200,
        &json!({ "data": { "repository": { "pullRequest": { "isInMergeQueue": is } } } }),
    )
}

fn enqueued() -> Response {
    Response::new(200, Headers::new(), ENQUEUED.as_bytes().to_vec())
}

/// The forge with pull request 7, head `7777…`, queued by `w`'s label after
/// a push from `6666…`, on a branch with a merge queue.
fn scripted() -> Forge {
    Forge::default()
        .answering("GET https://api.github.com/repos/o/r", &[answer(200, &repository(&json!({})))])
        .answering(
            "GET https://api.github.com/repos/o/r/branches/main",
            &[answer(200, &json!({ "name": "main", "commit": { "sha": BASE }, "protected": false }))],
        )
        .ruled(&json!([{ "type": "merge_queue" }]))
        .answering(
            "GET https://api.github.com/repos/o/r/pulls?state=open&base=main&sort=updated&direction=desc&per_page=100",
            &[answer(200, &json!([pull(HEAD, &["herald:merge"])]))],
        )
        .answering(PULL, &[answer(200, &pull(HEAD, &["herald:merge"]))])
        .answering(EVENTS, &[answer(200, &json!([labeled()]))])
        .answering(PERMISSION, &[writer(true)])
        .answering(
            "GET https://api.github.com/repos/fork/r/activity?ref=refs%2Fheads%2Ftopic&direction=desc&per_page=100",
            &[answer(200, &json!([push(PUSHED_OVER, "2026-11-01T10:00:00Z")]))],
        )
        .answering(QUEUED, &[queued(false)])
        .answering(GRAPHQL, &[enqueued()])
}

fn key() -> GestureKey {
    GestureKey {
        api: GITHUB_API.to_owned(),
        repository: "o/r".to_owned(),
        number: 7,
        gesture: 501,
        made: herald_core::merging::Made::Forge,
    }
}

/// When the forge recorded the gesture [`key`] names.
fn gestured_at() -> jiff::Timestamp {
    "2026-11-01T11:00:00Z".parse().unwrap()
}

fn the_secrets() -> FakeSecrets {
    secrets()
        .with("HERALD_READ", "read-value")
        .with("HERALD_MERGE", "write-value")
}

/// What the queue's read, applied where `apply`, came to, the store `store`
/// keeping its records, reached through `forge`, with `held` secrets.
fn run(
    extra: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    apply: bool,
) -> Vec<Next> {
    run_within(extra, (store, forge, held), (apply, Budget::UNBOUNDED))
}

/// What [`run`] comes to within `budget`.
fn run_within(
    extra: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    (apply, budget): (bool, Budget<'_>),
) -> Vec<Next> {
    run_config(
        &format!("{QUEUE}{extra}"),
        (store, forge, held),
        (apply, budget),
    )
}

/// What the queue `queued` configures comes to, as [`run_within`] says.
fn run_config(
    queued: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    (apply, budget): (bool, Budget<'_>),
) -> Vec<Next> {
    run_on(queued, (store, forge, held), (apply, budget), GITHUB_API)
}

/// What [`run_config`] comes to on the forge whose API is `api`.
fn run_on(
    queued: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    (apply, budget): (bool, Budget<'_>),
    api: &str,
) -> Vec<Next> {
    let read = run_read_on(queued, (store, forge, held), (apply, budget), api);
    let Found::Entries(entries) = &read.found else {
        panic!("{read:?} {:?}", forge.lines());
    };
    let mut nexts: Vec<Next> = read
        .idle
        .iter()
        .map(|why| Next::Took(Took::Refused(why.clone())))
        .collect();
    nexts.extend(entries.iter().map(|judged| judged.next.clone()));
    nexts
}

/// The read of the queue `queued` configures, as [`run_within`] makes it.
fn run_read(
    queued: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    (apply, budget): (bool, Budget<'_>),
) -> MergeQueueRead {
    run_read_on(queued, (store, forge, held), (apply, budget), GITHUB_API)
}

/// What [`run_read`] reads on the forge whose API is `api`.
fn run_read_on(
    queued: &str,
    (store, forge, held): (&Failing, &Forge, &FakeSecrets),
    (apply, budget): (bool, Budget<'_>),
    api: &str,
) -> MergeQueueRead {
    let config = config(queued);
    let prepared = pollster::block_on(prepare(&config, held, &FakeMacs, Uses::Polls)).unwrap();
    let connected: Connected<Forge> = prepared.connect(|_| Ok::<_, ()>(forge.clone())).unwrap();
    let clock = FakeClock::at(NOON);
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store,
        clock: &clock,
        signer: &FakeMacs,
        budget,
    };
    let flow = (&config, &connected, &ports);
    let asked = (Some("app"), Printed::Asked);
    let bases = Mutex::new(Vec::new());
    let connect = |base: Base<'_>| {
        if let Base::At(at) = base {
            bases.lock().unwrap().push(at.to_owned());
        }
        Ok(forge.clone())
    };
    let handing = Handing {
        secrets: held,
        connect: &connect,
        timer: forge,
    };
    let read = if apply {
        pollster::block_on(merge_apply(flow, &handing, asked))
    } else {
        pollster::block_on(merge_queues(flow, asked))
    }
    .unwrap();
    let bases = bases.into_inner().unwrap();
    assert!(bases.iter().all(|base| base == api), "{bases:?}");
    if !apply {
        assert_eq!(bases, Vec::<String>::new());
    }
    read.into_iter().next().unwrap()
}

fn record(store: &Failing) -> Option<GestureRecord> {
    pollster::block_on(store.inner.gesture(&key()))
        .unwrap()
        .map(|kept| kept.value)
}

#[test]
fn a_pull_request_due_is_handed_over_once_with_the_write_credential_alone() {
    let store = healthy();
    let forge = scripted();
    assert_eq!(
        run("", (&store, &forge, &the_secrets()), false),
        [Next::HandOff]
    );
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    assert_eq!(record(&store), None);
    assert_eq!(
        run("", (&store, &forge, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
    assert_eq!(forge.carrying("write-value"), [GRAPHQL]);
    assert!(
        forge
            .carrying("read-value")
            .iter()
            .all(|line| line.starts_with("GET ") || line == IN_QUEUE || line == QUEUED)
    );
    let sent = forge.lines();
    let asked = sent.iter().position(|line| line == QUEUED).unwrap();
    let called = sent.iter().position(|line| line == GRAPHQL).unwrap();
    assert!(asked < called, "{sent:?}");
    assert_eq!(
        forge.bodies(GRAPHQL)[0]["variables"],
        json!({ "id": "PR_7", "head": HEAD })
    );
    let lines = forge.lines();
    let call = lines.iter().position(|line| line == GRAPHQL).unwrap();
    let fresh = lines[..call].iter().rposition(|line| line == PULL).unwrap();
    assert!(lines[fresh..call].contains(&EVENTS.to_owned()), "{lines:?}");
    assert!(
        lines[fresh..call].contains(&PERMISSION.to_owned()),
        "{lines:?}"
    );
    assert_eq!(
        record(&store).unwrap().hand_off,
        Some(HandOff {
            head: HEAD.to_owned(),
            base: BASE.to_owned(),
            credential: "HERALD_MERGE".to_owned(),
            at: NOON,
            outcome: HandedOff::Queued,
        })
    );
    let again = scripted();
    for apply in [false, true] {
        assert_eq!(
            run("", (&store, &again, &the_secrets()), apply),
            [Next::Handed {
                outcome: HandedOff::Queued,
                at: NOON
            }]
        );
    }
    assert_eq!(again.carrying("write-value"), Vec::<String>::new());
}

#[test]
fn the_dry_run_and_every_read_path_need_no_write_credential_and_never_send_it() {
    let store = healthy();
    let forge = scripted();
    let read_only = secrets().with("HERALD_READ", "read-value");
    assert_eq!(
        run("", (&store, &forge, &read_only), false),
        [Next::HandOff]
    );
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    let unwritten = run("", (&store, &forge, &read_only), true);
    assert!(
        matches!(&unwritten[..], [Next::Took(Took::Refused(why))] if why.contains("the write credential could not be read")),
        "{unwritten:?}"
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
    let same = secrets()
        .with("HERALD_READ", "one-value")
        .with("HERALD_MERGE", "one-value");
    assert_eq!(
        run("", (&store, &forge, &same), true),
        [Next::Took(Took::Refused(UNSEPARATED.to_owned()))]
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_head_moved_a_role_lost_or_a_cancel_since_the_queue_s_read_hands_nothing_over() {
    let moved = scripted().answering(PULL, &[answer(200, &pull(NEW_HEAD, &["herald:merge"]))]);
    let unroled = scripted().answering(PERMISSION, &[writer(true), writer(false)]);
    let cancelled = scripted().answering(
        EVENTS,
        &[
            answer(200, &json!([labeled()])),
            answer(
                200,
                &json!([labeled(), { "id": 502, "event": "unlabeled", "actor": { "login": "x", "id": 3 },
                "created_at": "2026-11-01T11:30:00Z", "label": { "name": "herald:merge" } }]),
            ),
        ],
    );
    for (forge, took) in [
        (moved, Took::HeadMoved),
        (unroled, Took::Refused(GONE.to_owned())),
        (cancelled, Took::Refused(GONE.to_owned())),
    ] {
        let store = healthy();
        assert_eq!(
            run("", (&store, &forge, &the_secrets()), true),
            [Next::Took(took)]
        );
        assert!(
            !forge.lines().contains(&GRAPHQL.to_owned()),
            "{:?}",
            forge.lines()
        );
        assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
        assert_eq!(record(&store), None);
    }
}

#[test]
fn a_forge_refusal_is_recorded_as_head_moved_where_the_head_read_back_moved() {
    let refused = answer(
        200,
        &json!({ "errors": [{ "message": "Expected head oid does not match" }] }),
    );
    let pulls = [
        answer(200, &pull(HEAD, &["herald:merge"])),
        answer(200, &pull(NEW_HEAD, &["herald:merge"])),
    ];
    let moved = scripted()
        .answering(GRAPHQL, std::slice::from_ref(&refused))
        .answering(PULL, &pulls);
    let store = healthy();
    assert_eq!(
        run("", (&store, &moved, &the_secrets()), true),
        [Next::Took(Took::HeadMoved)]
    );
    assert_eq!(
        record(&store).unwrap().hand_off.unwrap().outcome,
        HandedOff::HeadMoved
    );
    let stood = scripted().answering(GRAPHQL, &[refused]);
    let store = healthy();
    assert_eq!(
        run("", (&store, &stood, &the_secrets()), true),
        [Next::Took(Took::Declined(
            "the forge refused it: Expected head oid does not match".to_owned()
        ))]
    );
    assert_eq!(
        record(&store).unwrap().hand_off.unwrap().outcome,
        HandedOff::Refused
    );
    let again = scripted();
    assert_eq!(
        run("", (&store, &again, &the_secrets()), true),
        [Next::Handed {
            outcome: HandedOff::Refused,
            at: NOON
        }]
    );
    assert!(!again.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_lost_answer_is_read_back_and_never_asked_again() {
    for (back, outcome, took) in [
        (true, HandedOff::Queued, Took::Queued),
        (false, HandedOff::Unsettled, Took::Unsettled),
    ] {
        let lost = scripted()
            .answering(GRAPHQL, &[answer(502, &json!({}))])
            .answering(QUEUED, &[queued(false), queued(back)]);
        let store = healthy();
        assert_eq!(
            run("", (&store, &lost, &the_secrets()), true),
            [Next::Took(took)]
        );
        assert_eq!(record(&store).unwrap().hand_off.unwrap().outcome, outcome);
        assert_eq!(lost.carrying("write-value"), [GRAPHQL]);
        assert_eq!(lost.carrying("read-value").last().unwrap(), QUEUED);
    }
}

#[test]
fn a_queue_read_that_fails_right_before_the_step_hands_nothing_over_and_writes_nothing() {
    let unsaid = json!({ "data": { "repository": null } });
    for back in [answer(502, &json!({})), answer(200, &unsaid)] {
        let forge = scripted().answering(QUEUED, &[back]);
        let store = healthy();
        let ran = run("", (&store, &forge, &the_secrets()), true);
        assert!(
            matches!(&ran[..], [Next::Took(Took::Refused(why))]
                if why.starts_with("whether it is already in the forge's queue could not be read")),
            "{ran:?}"
        );
        assert_eq!(record(&store), None);
        assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
        assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    }
}

#[test]
fn a_queue_whose_branch_cannot_be_read_steps_nothing_and_says_why() {
    let forge = scripted().answering(
        "GET https://api.github.com/repos/o/r/branches/main",
        &[answer(502, &json!({}))],
    );
    let store = healthy();
    let read = run_read(
        QUEUE,
        (&store, &forge, &the_secrets()),
        (true, Budget::UNBOUNDED),
    );
    assert!(
        matches!(&read.found, Found::Unread(Some(why)) if !why.is_empty()),
        "{read:?}"
    );
    assert!(read.idle.is_empty(), "{read:?}");
    assert!(matches!(&read.cancels, Cancels::Read(cancels) if cancels.is_empty()));
    assert_eq!(record(&store), None);
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
    assert!(!forge.lines().contains(&PULL.to_owned()));
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
}

fn kept(store: &Failing, outcome: HandedOff) {
    let record = GestureRecord {
        key: key(),
        by: "w".to_owned(),
        at: gestured_at(),
        queue: "app".to_owned(),
        seen: HEAD.to_owned(),
        seen_at: NOON,
        hand_off: Some(HandOff {
            head: HEAD.to_owned(),
            base: BASE.to_owned(),
            credential: "HERALD_MERGE".to_owned(),
            at: NOON,
            outcome,
        }),
        taken_out: Vec::new(),
        own: herald_core::merging::Own::default(),
        entered_by: None,
    };
    pollster::block_on(store.inner.put_gesture(&record, None)).unwrap();
}

#[test]
fn a_step_recorded_before_a_crash_is_never_taken_again_and_one_never_sent_is() {
    let store = healthy();
    kept(&store, HandedOff::Calling);
    let forge = scripted();
    assert_eq!(
        run("", (&store, &forge, &the_secrets()), true),
        [Next::Handed {
            outcome: HandedOff::Calling,
            at: NOON
        }]
    );
    assert_eq!(forge.carrying("write-value"), Vec::<String>::new());
    let store = healthy();
    kept(&store, HandedOff::Unsent);
    let forge = scripted();
    assert_eq!(
        run("", (&store, &forge, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
    assert_eq!(forge.carrying("write-value"), [GRAPHQL]);
}

#[test]
fn a_record_that_cannot_be_written_first_hands_nothing_over_and_one_unsettled_says_so() {
    for (fault, took) in [
        (Fault::ActionsConflict, Took::Refused(RACED.to_owned())),
        (Fault::SettlesNoAction, Took::Unrecorded(HandedOff::Queued)),
    ] {
        let store = Failing { fault, ..healthy() };
        let forge = scripted();
        assert_eq!(
            run("", (&store, &forge, &the_secrets()), true),
            [Next::Took(took)]
        );
    }
    let store = Failing {
        fault: Fault::WritesActions,
        ..healthy()
    };
    let forge = scripted();
    let refused = run("", (&store, &forge, &the_secrets()), true);
    assert!(
        matches!(&refused[..], [Next::Took(Took::Refused(why))] if why.contains("could not be written")),
        "{refused:?}"
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_queue_the_server_runs_or_without_a_forge_queue_takes_no_step() {
    let store = healthy();
    let forge = scripted();
    let nexts = run(
        "applied_by = \"server\"\n",
        (&store, &forge, &the_secrets()),
        true,
    );
    assert_eq!(
        nexts,
        [Next::Took(Took::Refused(SERVED.to_owned())), Next::Idle]
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
    assert_eq!(record(&store), None);
    let queueless = scripted().ruled(&json!([]));
    let store = healthy();
    let nexts = run("", (&store, &queueless, &the_secrets()), true);
    assert!(
        matches!(&nexts[..], [Next::Took(Took::Refused(why)), Next::Idle] if why.contains("requires a merge queue")),
        "{nexts:?}"
    );
    assert!(!queueless.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_seen_head_is_recorded_by_the_first_apply_and_vouches_from_then_on() {
    let store = healthy();
    let forge = scripted();
    assert_eq!(
        run(
            "vouches = \"seen\"\n",
            (&store, &forge, &the_secrets()),
            false
        ),
        [Next::HandOff]
    );
    assert_eq!(record(&store), None);
    assert_eq!(
        run(
            "vouches = \"seen\"\n",
            (&store, &forge, &the_secrets()),
            true
        ),
        [Next::Took(Took::Queued)]
    );
    let kept = record(&store).unwrap();
    assert_eq!((kept.seen.as_str(), kept.seen_at), (HEAD, NOON));
    let store = healthy();
    kept_seen(&store, PUSHED_OVER);
    let moved = scripted();
    assert_eq!(
        run(
            "vouches = \"seen\"\n",
            (&store, &moved, &the_secrets()),
            true
        ),
        [Next::Verdict(herald_core::merging::Verdict::Leaves(
            herald_core::merging::Left::HeadMoved
        ))]
    );
    assert!(!moved.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_seen_head_that_cannot_be_read_or_recorded_vouches_for_nothing() {
    for fault in [Fault::ReadsActions, Fault::WritesActions] {
        let store = Failing { fault, ..healthy() };
        let forge = scripted();
        let nexts = run(
            "vouches = \"seen\"\n",
            (&store, &forge, &the_secrets()),
            true,
        );
        assert_eq!(
            nexts,
            [Next::Verdict(herald_core::merging::Verdict::Leaves(
                herald_core::merging::Left::Unrecorded
            ))],
            "{fault:?}"
        );
        assert_eq!(record(&store), None);
        assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
    }
}

fn kept_seen(store: &Failing, seen: &str) {
    let record = GestureRecord {
        key: key(),
        by: "w".to_owned(),
        at: gestured_at(),
        queue: "app".to_owned(),
        seen: seen.to_owned(),
        seen_at: NOON,
        hand_off: None,
        taken_out: Vec::new(),
        own: herald_core::merging::Own::default(),
        entered_by: None,
    };
    pollster::block_on(store.inner.put_gesture(&record, None)).unwrap();
}

#[test]
fn a_gesture_made_again_after_one_was_refused_is_another_record_and_is_handed_over() {
    let store = healthy();
    kept(&store, HandedOff::Refused);
    let again = scripted().answering(
        EVENTS,
        &[answer(
            200,
            &json!([
                labeled(),
                label("unlabeled", 502, "11:10"),
                label("labeled", 503, "11:20")
            ]),
        )],
    );
    assert_eq!(
        run("", (&store, &again, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
    let made_again = GestureKey {
        gesture: 503,
        ..key()
    };
    let kept_again = pollster::block_on(store.inner.gesture(&made_again))
        .unwrap()
        .unwrap();
    assert_eq!(
        kept_again.value.hand_off.unwrap().outcome,
        HandedOff::Queued
    );
    let same_second = scripted().answering(
        EVENTS,
        &[answer(200, &json!([label("labeled", 504, "11:00")]))],
    );
    let store = healthy();
    kept(&store, HandedOff::Refused);
    assert_eq!(
        run("", (&store, &same_second, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
}

#[test]
fn a_gesture_by_one_without_the_role_is_no_entry_and_leaves_no_record() {
    let unroled = scripted().answering(PERMISSION, &[writer(false)]);
    let store = healthy();
    for apply in [false, true] {
        let read = run("", (&store, &unroled, &the_secrets()), apply);
        assert_eq!(read, Vec::<Next>::new());
    }
    assert_eq!(record(&store), None);
    assert!(!unroled.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_pull_request_that_cannot_be_read_again_or_a_call_the_budget_never_sent_hands_nothing_over() {
    let unread = scripted().answering(PULL, &[answer(500, &json!({}))]);
    let store = healthy();
    let refused = run("", (&store, &unread, &the_secrets()), true);
    assert!(
        matches!(&refused[..], [Next::Took(Took::Refused(why))] if why.starts_with("it could not be read again right before the step")),
        "{refused:?}"
    );
    assert!(!unread.lines().contains(&GRAPHQL.to_owned()));
    assert_eq!(record(&store), None);
    let store = healthy();
    let spent = scripted();
    let budget = Budget {
        until: Some(NOON),
        ..Budget::UNBOUNDED
    };
    assert_eq!(
        run_within("", (&store, &spent, &the_secrets()), (true, budget)),
        [Next::Took(Took::Refused(
            HandedOff::Unsent.said().to_owned()
        ))]
    );
    assert!(!spent.lines().contains(&GRAPHQL.to_owned()));
    assert_eq!(
        record(&store).unwrap().hand_off.unwrap().outcome,
        HandedOff::Unsent
    );
    let again = scripted();
    assert_eq!(
        run("", (&store, &again, &the_secrets()), true),
        [Next::Took(Took::Queued)]
    );
}

#[test]
fn a_queue_that_takes_no_step_records_no_first_seen_head() {
    let store = healthy();
    let forge = scripted();
    let nexts = run(
        "applied_by = \"server\"\nvouches = \"seen\"\n",
        (&store, &forge, &the_secrets()),
        true,
    );
    assert_eq!(
        nexts,
        [Next::Took(Took::Refused(SERVED.to_owned())), Next::Idle]
    );
    assert_eq!(record(&store), None);
}

#[test]
fn a_gesture_the_forge_names_no_id_for_is_never_handed_over() {
    let unnamed = json!({ "event": "labeled", "actor": { "login": "w", "id": 2 },
        "created_at": "2026-11-01T11:00:00Z", "label": { "name": "herald:merge" } });
    let forge = scripted().answering(EVENTS, &[answer(200, &json!([unnamed]))]);
    let store = healthy();
    let read = run_read(
        QUEUE,
        (&store, &forge, &the_secrets()),
        (true, Budget::UNBOUNDED),
    );
    assert!(matches!(read.found, Found::Unread(Some(_))), "{read:?}");
    assert_eq!(record(&store), None);
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn a_call_that_cannot_be_made_or_an_app_token_never_minted_is_recorded_unsent() {
    let forge = scripted();
    let store = healthy();
    let refused = run("", (&store, &forge, &uncarried()), true);
    assert!(
        matches!(&refused[..], [Next::Took(Took::Refused(why))] if why.starts_with("the pull request could not be read: ")),
        "{refused:?}"
    );
    assert_eq!(
        record(&store).unwrap().hand_off.unwrap().outcome,
        HandedOff::Unsent
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
    let app = "[github_apps.merger]\nclient_id = \"Iv23liMerger\"\nprivate_key = { secret = \"HERALD_MERGER_KEY\" }\n";
    let as_app = format!("{QUEUE}{app}").replace(
        "write = { token = { secret = \"HERALD_MERGE\" } }",
        "write = { app = \"merger\" }",
    );
    let store = healthy();
    let forge = scripted();
    let held = the_secrets().with("HERALD_MERGER_KEY", &herald_testing::rsa_pem(2));
    let unminted = run_config(&as_app, (&store, &forge, &held), (true, Budget::UNBOUNDED));
    assert!(
        matches!(&unminted[..], [Next::Took(Took::Refused(why))] if why.starts_with("the write App's token could not be minted")),
        "{unminted:?}"
    );
    assert_eq!(
        record(&store).unwrap().hand_off.unwrap().outcome,
        HandedOff::Unsent
    );
    assert!(!forge.lines().contains(&GRAPHQL.to_owned()));
}

#[test]
fn an_entry_not_due_passes_by_the_hand_off_untouched() {
    let mut draft = pull(NEW_HEAD, &["herald:merge"]);
    draft["number"] = json!(8);
    draft["draft"] = json!(true);
    let forge = scripted()
        .answering(
            "GET https://api.github.com/repos/o/r/pulls?state=open&base=main&sort=updated&direction=desc&per_page=100",
            &[answer(200, &json!([pull(HEAD, &["herald:merge"]), draft]))],
        )
        .answering(
            "GET https://api.github.com/repos/o/r/issues/8/events?per_page=100",
            &[answer(200, &json!([label("labeled", 801, "11:30")]))],
        );
    let store = healthy();
    assert_eq!(
        run("", (&store, &forge, &the_secrets()), true),
        [Next::Took(Took::Queued), Next::Draft]
    );
}

mod taken;
