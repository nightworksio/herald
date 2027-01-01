//! A press of a Re-run button: the presser signed in at the forge by its
//! device flow, a Done press asking after the sign-in once, their login
//! held to the one the operator names and their role read before the step,
//! the offer taken in hand once, and the planned job re-run as
//! `herald rerun --apply` re-runs it (ADR-0068, ADR-0098, ADR-0105).

use std::collections::BTreeMap;

use herald_config::{Config, Uses, load};
use herald_core::{
    Confirm, DestinationName, OFFER_BYTES, Offer, OfferButton, OfferId, Place, PlannedJob, Pressed,
    SourceName, Stage, Target, Verb,
};
use herald_flows::{Answer, Budget, Connected, PRESSLESS, Ports, Presses, prepare, press};
use herald_ports::{Actions as _, Base};
use herald_testing::{FakeClock, FakeMacs, FakeSecrets};
use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::{Sealer, Signer};
use lunarlight_rand::Random;
use serde_json::json;

use super::{Answers, CALL, DEVICE, REPOSITORY, SIGNED, checked, planned, scripted, signed_in};
use crate::boards::flaky;
use crate::harness::{Failing, Fault, NOON, Script, healthy};

/// The head of a request a Review press approves, a whole commit id.
const HEAD: &str = "1111111111111111111111111111111111111111";
const TEAM: &str = "T0123456789";
const CHANNEL: &str = "C0123456789";
const POSTED: &str = "1793448000.000100";
const ADA: &str = "U0ADA00000";

fn config(login: &str) -> Config {
    load(
        "herald.toml",
        &config_text(login),
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn config_text(login: &str) -> String {
    format!(
        r#"version = 1
[store]
kind = "sqlite"
[destinations.team]
kind = "slack"
token = {{ secret = "HERALD_SLACK_TOKEN" }}
team = "{TEAM}"
[destinations.team.interactions]
signing = {{ secret = "HERALD_SLACK_SIGNING" }}
[sources.open]
kind = "github"
repository = "o/open"
token = {{ secret = "HERALD_GITHUB_TOKEN" }}
write = {{ token = {{ secret = "HERALD_RERUN" }} }}
sign_in = {{ client_id = "Iv23liClient" }}
[views.kept]
sources = ["open"]
mode = "kept"
reconcile = "1d"
[rules.flaky]
view = "kept"
flaky = {{ rerun = true }}
every = "1h"
at = "00:00"
[people.ada]
chat = {{ team = "{ADA}" }}
forge = {{ "github.com" = "{login}" }}
"#
    )
}

fn secrets() -> FakeSecrets {
    super::secrets()
        .with("HERALD_SLACK_TOKEN", "xoxb-t0ken")
        .with("HERALD_SLACK_SIGNING", "signing-secret")
}

fn offer(confirm: Confirm) -> Offer {
    Offer {
        id: OfferId::drawn([4; OFFER_BYTES]),
        verb: Verb::Rerun,
        destination: DestinationName::new("team"),
        workspace: TEAM.to_owned(),
        channel: CHANNEL.to_owned(),
        message: POSTED.to_owned(),
        target: Target {
            host: "github.com".to_owned(),
            repository: "o/open".to_owned(),
            number: 1,
            head: Some("h1".to_owned()),
            page: "https://github.com/o/open/pull/1/files".to_owned(),
            source: Some(SourceName::new("open")),
            rule: Some("flaky".to_owned()),
            job: Some(PlannedJob {
                run: "42".to_owned(),
                job: "420".to_owned(),
            }),
        },
        expires: NOON.checked_add(SignedDuration::from_hours(24)).unwrap(),
        confirm,
        snoozes: None,
        signing: BTreeMap::new(),
        handing: BTreeMap::new(),
        pressed: None,
        route: Some(herald_core::RouteId::new("plans")),
    }
}

fn pressed(stage: Stage) -> Pressed {
    Pressed {
        destination: DestinationName::new("team"),
        workspace: Some(TEAM.to_owned()),
        place: Place::new(CHANNEL),
        message: if stage == Stage::Pressed {
            POSTED.to_owned()
        } else {
            "1793448000.000900".to_owned()
        },
        user: ADA.to_owned(),
        button: OfferButton {
            verb: Verb::Rerun,
            id: OfferId::drawn([4; OFFER_BYTES]),
            stage,
        },
    }
}

/// A store holding the plan's pull request and `offer`.
fn held(offer: &Offer) -> Failing {
    let store = healthy();
    flaky(&store, "Change");
    pollster::block_on(store.inner.put_offer(offer, None)).unwrap();
    store
}

fn kept(store: &Failing) -> Offer {
    pollster::block_on(store.inner.offer(&OfferId::drawn([4; OFFER_BYTES])))
        .unwrap()
        .unwrap()
        .value
}

/// `pressed` answered at `at` under `config` over `store`, every
/// connection answered by `script`, where `presses` says the host takes
/// presses that sign in.
fn answered(
    (config, store): (&Config, &Failing),
    script: &Script,
    (pressed, at): (&Pressed, Timestamp),
    takes: bool,
) -> Answer {
    answered_by(
        (config, store),
        script,
        (pressed, at),
        (takes.then(secrets), &FakeMacs),
    )
}

/// [`answered`], signed and sealed by `signer`, signing in through
/// `secrets` where the host takes presses that sign in.
fn answered_by<G: Signer + Sealer + Random>(
    (config, store): (&Config, &Failing),
    script: &Script,
    (pressed, at): (&Pressed, Timestamp),
    (secrets, signer): (Option<FakeSecrets>, &G),
) -> Answer {
    answered_over(
        ((config, config), store),
        script,
        (pressed, at),
        (secrets, signer),
    )
}

/// [`answered_by`], the run's connections prepared from `prepared` and
/// the press answered under `config`.
fn answered_over<G: Signer + Sealer + Random>(
    ((prepared, config), store): ((&Config, &Config), &Failing),
    script: &Script,
    (pressed, at): (&Pressed, Timestamp),
    (secrets, signer): (Option<FakeSecrets>, &G),
) -> Answer {
    let prepared =
        pollster::block_on(prepare(prepared, &self::secrets(), &FakeMacs, Uses::Serves)).unwrap();
    let connected: Connected<Script> = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let clock = FakeClock::at(at);
    let missed = herald_flows::Missed::default();
    let refusing = herald_flows::RefusalCounts::default();
    let entries = herald_flows::Entries::default();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: Some(herald_flows::Recorded {
            run: herald_core::RunKind::Server,
            entries: &entries,
            missed: &missed,
            refusing: &refusing,
        }),
        store,
        clock: &clock,
        signer,
        budget: Budget::UNBOUNDED,
    };
    let connect = |_: Base<'_>| Ok::<_, String>(script.clone());
    let takes = secrets.is_some();
    let held = secrets.unwrap_or_default();
    let reaching = Presses {
        secrets: &held,
        connect: &connect,
    };
    assert!(format!("{reaching:?}").starts_with("Presses"));
    let answer = pollster::block_on(press(
        (config, &connected, &ports),
        takes.then_some(&reaching),
        pressed,
    ));
    pollster::block_on(herald_flows::entries_kept(config, &ports));
    answer
}

fn device() -> Answers {
    vec![(
        DEVICE,
        200,
        json!({ "device_code": "device-value", "user_code": "WDJB-MJHT",
            "verification_uri": "https://github.com/login/device", "expires_in": 900, "interval": 5 })
        .to_string(),
    )]
}

/// The sign-in's answers after the device code: the token and what reads
/// its login, `octocat`.
fn token() -> Answers {
    signed_in().into_iter().skip(2).collect()
}

const SIGN_IN: &str = "Sign in at https://github.com/login/device with the code WDJB\\-MJHT within 15 minutes, then press Done.";

#[test]
fn a_re_run_press_signs_in_and_its_done_press_re_runs_the_planned_job_once() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    let script = scripted(&[device()]);
    let answer = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        format!("o\\/open#1 at h1: herald will re-run its failed job 420 once. {SIGN_IN}")
    );
    let button = answer.button.unwrap();
    assert_eq!(
        (button.id, button.label.as_str()),
        (pressed(Stage::Done).button.id(), "Done")
    );
    let signing = kept(&store).signing;
    let kept_in = &signing[ADA];
    assert_eq!(
        kept_in.expires,
        NOON.checked_add(SignedDuration::from_mins(15)).unwrap()
    );
    assert!(!kept_in.sealed.contains("device-value"), "{kept_in:?}");
    let pending = scripted(&[vec![(
        SIGNED,
        200,
        json!({ "error": "authorization_pending" }).to_string(),
    )]]);
    let answer = answered(
        (&config, &store),
        &pending,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "You have not finished signing in yet; finish, then press Done again."
    );
    assert!(kept(&store).signing.contains_key(ADA));
    let script = scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": true } }).to_string(),
        )],
        planned(),
        checked("h1", 1),
        vec![(CALL, 201, String::new())],
    ]);
    let answer = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(answer.said, "The job 420 of o\\/open#1 is re-run.");
    assert_eq!(answer.button, None);
    let done = kept(&store);
    assert_eq!((done.pressed, done.signing.len()), (Some(NOON), 0));
    assert!(
        script.seen().iter().any(|line| line.ends_with(CALL)),
        "{:?}",
        script.seen()
    );
    let again = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(
        again.said,
        "This was pressed already, and its work is in hand."
    );
}

#[test]
fn a_done_press_whose_job_the_plan_no_longer_holds_re_runs_nothing() {
    let config = config("octocat");
    let gone = Offer {
        target: Target {
            job: Some(PlannedJob {
                run: "42".to_owned(),
                job: "999".to_owned(),
            }),
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    };
    let store = held(&gone);
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let script = scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": true } }).to_string(),
        )],
        planned(),
    ]);
    let answer = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert!(
        answer
            .said
            .starts_with("Nothing was done: the plan no longer holds this job on this head"),
        "{}",
        answer.said
    );
    assert!(
        !script.seen().iter().any(|line| line.ends_with(CALL)),
        "{:?}",
        script.seen()
    );
}

#[test]
fn a_route_confirming_by_an_answer_asks_before_the_sign_in_and_one_confirming_none_names_nothing() {
    let config = config("octocat");
    let store = held(&offer(Confirm::Answer));
    let script = scripted(&[device()]);
    let asked = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(
        asked.said,
        "o\\/open#1 at h1: herald will re-run its failed job 420 once."
    );
    let button = asked.button.unwrap();
    assert_eq!(
        (button.id, button.label.as_str()),
        (pressed(Stage::Confirmed).button.id(), "Confirm")
    );
    assert!(script.seen().is_empty(), "{:?}", script.seen());
    let confirmed = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Confirmed), NOON),
        true,
    );
    assert!(confirmed.said.ends_with(SIGN_IN), "{}", confirmed.said);
    let store = held(&offer(Confirm::None));
    let bare = answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(bare.said, SIGN_IN);
}

#[test]
fn a_sign_in_as_another_login_or_below_the_role_re_runs_nothing() {
    let store = held(&offer(Confirm::SignIn));
    let config = config("ada");
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let answer = answered(
        (&config, &store),
        &scripted(&[token()]),
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "You signed in as octocat, not as the person herald knows you as; nothing was done."
    );
    assert_eq!(kept(&store).pressed, None);
    let config = self::config("octocat");
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let short = scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": false, "pull": true } }).to_string(),
        )],
    ]);
    let answer = answered(
        (&config, &store),
        &short,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "Nothing was done: re\\-running a job asks for the write role on o\\/open\\, which you do not hold."
    );
    assert_eq!(kept(&store).pressed, None);
}

#[test]
fn a_done_press_with_no_sign_in_kept_or_on_a_host_taking_no_presses_does_nothing() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    let answer = answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "No sign-in of yours is in hand; press the post's button again."
    );
    let answer = answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Pressed), NOON),
        false,
    );
    assert!(
        answer
            .said
            .starts_with("Nothing was done: this host takes no press")
            && PRESSLESS.starts_with("this host takes no press"),
        "{}",
        answer.said
    );
    let done_here = answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Done), NOON),
        false,
    );
    assert_eq!(done_here.said, answer.said);
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let later = NOON.checked_add(SignedDuration::from_mins(15)).unwrap();
    let answer = answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Done), later),
        true,
    );
    assert_eq!(
        answer.said,
        "No sign-in of yours is in hand; press the post's button again."
    );
    let unwritable = Failing {
        fault: Fault::WritesActions,
        inner: store.inner,
        ..healthy()
    };
    let answer = answered(
        (&config, &unwritable),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert!(
        answer
            .trouble
            .as_deref()
            .is_some_and(|trouble| trouble.starts_with("the offer could not be written")),
        "{answer:?}"
    );
}

fn snooze() -> Offer {
    Offer {
        verb: Verb::Snooze,
        snoozes: Some(SignedDuration::from_hours(24)),
        target: Target {
            job: None,
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    }
}

fn snoozing(stage: Stage) -> Pressed {
    let mut pressed = pressed(stage);
    pressed.button.verb = Verb::Snooze;
    pressed
}

fn signed_with(permissions: &serde_json::Value) -> Script {
    scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": permissions }).to_string(),
        )],
    ])
}

#[test]
fn a_snooze_press_by_a_writer_snoozes_the_rule_s_nudges_of_the_pull_request_for_its_length() {
    let config = config("octocat");
    let store = held(&snooze());
    let asked = answered(
        (&config, &store),
        &scripted(&[device()]),
        (&snoozing(Stage::Pressed), NOON),
        true,
    );
    assert!(
        asked
            .said
            .starts_with("o\\/open#1 at h1: herald will snooze its nudges for a day."),
        "{}",
        asked.said
    );
    let done = answered(
        (&config, &store),
        &signed_with(&json!({ "push": true })),
        (&snoozing(Stage::Done), NOON),
        true,
    );
    let until = NOON.checked_add(SignedDuration::from_hours(24)).unwrap();
    assert_eq!(
        done.said,
        format!("The nudges of o\\/open#1 are snoozed until {until}.")
    );
    let key = herald_core::SnoozeKey {
        rule: "flaky".to_owned(),
        host: "github.com".to_owned(),
        repository: "o/open".to_owned(),
        number: 1,
    };
    let kept = pollster::block_on(store.inner.snoozed(&key))
        .unwrap()
        .unwrap()
        .value;
    assert_eq!((kept.until, kept.by.as_str()), (until, "octocat"));
}

#[test]
fn a_snooze_press_by_one_who_neither_wrote_nor_reviews_nor_writes_is_refused() {
    let config = config("octocat");
    let store = held(&snooze());
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&snoozing(Stage::Pressed), NOON),
        true,
    );
    let done = answered(
        (&config, &store),
        &signed_with(&json!({ "push": false, "pull": true })),
        (&snoozing(Stage::Done), NOON),
        true,
    );
    assert!(
        done.said
            .starts_with("Nothing was done: a snooze is the author"),
        "{}",
        done.said
    );
    assert_eq!(kept(&store).pressed, None);
}

/// `config` and `extra` with a Slack route taking the rule `flaky`'s
/// events, offering the buttons `act` names.
fn routed(act: &str, extra: &str) -> Config {
    let text = format!(
        "{}{extra}\n[[routes]]\nid = \"plans\"\nsources = [\"flaky\"]\ndestination = \"team\"\ntemplate = \"t\"\nchannel = \"{CHANNEL}\"\nprivate = true\nact = {act}\n[templates.t]\ntitle = \"{{{{ event.title }}}}\"\nbody = \"{{{{ event.body }}}}\"\n",
        config_text("octocat")
    );
    load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn ruled(kind: herald_core::Kind, extra: &[(&str, herald_core::Attribute)]) -> herald_core::Event {
    use herald_core::Attribute;
    let text = |text: &str| Attribute::Text(text.to_owned());
    let mut attributes: BTreeMap<String, Attribute> = [
        ("rule", text("flaky")),
        ("repository", text("o/open")),
        ("number", Attribute::Number(1.into())),
    ]
    .into_iter()
    .chain(extra.iter().cloned())
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    attributes.retain(|_, value| value != &text(""));
    herald_core::Event::normalise(herald_core::Draft {
        identity: format!("rule/flaky/{}", kind.as_str()),
        kind,
        project: "open".to_owned(),
        title: "Change".to_owned(),
        body: String::new(),
        links: BTreeMap::from([(
            "pull".to_owned(),
            "https://github.com/o/open/pull/1".to_owned(),
        )]),
        attributes,
        occurred: NOON,
    })
    .unwrap()
    .seen_as(herald_core::Visibility::Private)
}

/// The labels of the buttons that act on the one post `event` made under
/// `config`, and the offer of the first.
fn buttons(config: &Config, event: &herald_core::Event) -> (Vec<String>, Offer) {
    let store = healthy();
    let script = Script::answering(&[
        (
            "/api/chat.postMessage",
            200,
            &format!(r#"{{"ok":true,"channel":"{CHANNEL}","ts":"{POSTED}"}}"#),
        ),
        (
            &format!("/api/chat.getPermalink?channel={CHANNEL}&message_ts={POSTED}&team_id={TEAM}"),
            200,
            r#"{"ok":true,"permalink":"https://team.slack.com/archives/C0123456789/p1793448000000100"}"#,
        ),
    ]);
    let prepared = pollster::block_on(prepare(config, &secrets(), &FakeMacs, Uses::Polls)).unwrap();
    let connected: Connected<Script> = prepared.connect(|_| Ok::<_, ()>(script.clone())).unwrap();
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store: &store,
        clock: &FakeClock::at(NOON),
        signer: &FakeMacs,
        budget: Budget::UNBOUNDED,
    };
    pollster::block_on(herald_flows::announce(
        config,
        &connected,
        &ports,
        &SourceName::new("flaky"),
        event,
        "r1",
    ));
    let content: serde_json::Value = serde_json::from_slice(&script.bodies()[0]).unwrap();
    let elements = content["blocks"].as_array().unwrap().last().unwrap()["elements"]
        .as_array()
        .unwrap()
        .clone();
    let first = OfferButton::pressed(elements[0]["action_id"].as_str().unwrap()).unwrap();
    let offer = pollster::block_on(store.inner.offer(&first.id))
        .unwrap()
        .unwrap()
        .value;
    let labels = elements
        .iter()
        .map(|element| element["text"]["text"].as_str().unwrap().to_owned())
        .collect();
    (labels, offer)
}

#[test]
fn a_rule_s_plan_offers_re_run_and_its_nudge_a_snooze_for_each_length_through_the_source_reading_it()
 {
    use herald_core::{Attribute, Kind};
    let text = |text: &str| Attribute::Text(text.to_owned());
    let plan = ruled(
        Kind::RERUN,
        &[
            ("check", text("test")),
            ("head", text("h1")),
            ("flips", Attribute::Number(2.into())),
            ("run_id", text("42")),
            ("job_id", text("420")),
            (
                "call",
                text("POST https://api.github.com/repos/o/open/actions/jobs/420/rerun"),
            ),
        ],
    );
    let every = routed(r#"["rerun", "snooze", "review"]"#, "");
    let (labels, offer) = buttons(&every, &plan);
    assert_eq!(labels, ["Re-run", "Review"]);
    assert_eq!(
        (
            offer.verb,
            offer.target.source,
            offer.target.rule,
            offer.target.job
        ),
        (
            Verb::Rerun,
            Some(SourceName::new("open")),
            Some("flaky".to_owned()),
            Some(PlannedJob {
                run: "42".to_owned(),
                job: "420".to_owned(),
            })
        )
    );
    let runless = ruled(
        Kind::RERUN,
        &[
            ("check", text("test")),
            ("head", text("h1")),
            ("flips", Attribute::Number(2.into())),
            ("reason", text("no run")),
        ],
    );
    assert_eq!(buttons(&every, &runless).0, ["Review"]);
    let nudge = ruled(
        Kind::NUDGE,
        &[
            ("stage", text("1d")),
            ("turn", text("review")),
            ("reason", text("waiting on review")),
            ("waited", text("1d")),
            ("spell", text("2026-10-30T11:00:00Z")),
            ("bot", Attribute::Flag(false)),
        ],
    );
    let (labels, offer) = buttons(&every, &nudge);
    assert_eq!(labels, ["Snooze a day", "Snooze a week", "Review"]);
    assert_eq!(
        (offer.verb, offer.snoozes),
        (Verb::Snooze, Some(SignedDuration::from_hours(24)))
    );
}

/// `pressed` answered with every answer `parts` gives, after a sign-in was
/// started on a fresh store holding `offer`.
fn after_sign_in(config: &Config, offer: &Offer, parts: &[Answers], pressed: &Pressed) -> Answer {
    let store = held(offer);
    let started = answered(
        (config, &store),
        &scripted(&[device()]),
        (&pressed_at(pressed, Stage::Pressed), NOON),
        true,
    );
    assert!(started.button.is_some(), "{started:?}");
    answered((config, &store), &scripted(parts), (pressed, NOON), true)
}

fn pressed_at(pressed: &Pressed, stage: Stage) -> Pressed {
    let mut at = pressed.clone();
    at.button.stage = stage;
    if stage == Stage::Pressed {
        at.message = POSTED.to_owned();
    }
    at
}

fn granted(push: bool) -> Answers {
    vec![(
        REPOSITORY,
        200,
        json!({ "permissions": { "push": push, "pull": true } }).to_string(),
    )]
}

/// The sign-in's answers after the device code, its login `login`.
fn token_of(login: &str) -> Answers {
    token()
        .into_iter()
        .map(|(path, status, body)| {
            let body = body.replace("\"octocat\"", &format!("\"{login}\""));
            (path, status, body)
        })
        .collect()
}

#[test]
fn the_author_of_a_pull_request_snoozes_its_nudges_without_the_writer_role() {
    let config = config("ana");
    let done = after_sign_in(
        &config,
        &snooze(),
        &[token_of("ana"), granted(false)],
        &snoozing(Stage::Done),
    );
    assert!(
        done.said
            .starts_with("The nudges of o\\/open#1 are snoozed until"),
        "{done:?}"
    );
}

#[test]
fn a_reviewer_the_pull_request_asks_snoozes_its_nudges_without_the_writer_role() {
    let config = config("rey");
    let store = healthy();
    crate::boards::flaky_reviewed(&store, &["bo", "Rey"]);
    pollster::block_on(store.inner.put_offer(&snooze(), None)).unwrap();
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&snoozing(Stage::Pressed), NOON),
        true,
    );
    let done = answered(
        (&config, &store),
        &scripted(&[token_of("rey"), granted(false)]),
        (&snoozing(Stage::Done), NOON),
        true,
    );
    assert!(
        done.said
            .starts_with("The nudges of o\\/open#1 are snoozed until"),
        "{done:?}"
    );
}

mod approving;
mod failing;
mod herald;
mod kept;
mod queued;
mod stored;
mod told;
mod unsure;
