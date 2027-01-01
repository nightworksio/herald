//! What a press that signs in keeps: its entry in the activity record, the
//! offer's sign-ins of other pressers until they end, a sign-in sealed to
//! its presser alone, the offer written again only where its sign-in
//! ended, and a write App's own token never taken as the presser's
//! (ADR-0098, ADR-0099).

use herald_core::{Happening, OnPull, PendingSignIn, PressAnswer};

use super::*;

/// The last entry `store`'s activity record keeps.
fn last(store: &Failing) -> Happening {
    let mut days = pollster::block_on(herald_ports::Activity::activity_days(&store.inner)).unwrap();
    days.pop().unwrap().entries.pop().unwrap().did
}

/// The entry of Ada's re-run press, signed in as `signed_in`, answered as
/// `answer`.
fn rerun_entry(signed_in: Option<&str>, answer: PressAnswer) -> Happening {
    entry_of("octocat", signed_in, answer)
}

/// The entry of Ada's re-run press, known as `login`, signed in as
/// `signed_in`, answered as `answer`.
fn entry_of(login: &str, signed_in: Option<&str>, answer: PressAnswer) -> Happening {
    Happening::Press {
        destination: "team".to_owned(),
        workspace: Some(TEAM.to_owned()),
        chat: ADA.to_owned(),
        verb: Verb::Rerun,
        login: Some(login.to_owned()),
        signed_in: signed_in.map(str::to_owned),
        job: Some("420".to_owned()),
        pull: Some(OnPull {
            host: "github.com".to_owned(),
            repository: "o/open".to_owned(),
            number: 1,
            head: Some("h1".to_owned()),
        }),
        answer,
    }
}

fn signed_in_now(config: &Config, store: &Failing) {
    let answer = answered(
        (config, store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert!(answer.button.is_some(), "{answer:?}");
}

#[test]
fn each_step_of_a_re_run_press_is_kept_with_its_job_its_login_and_its_answer() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    assert_eq!(last(&store), rerun_entry(None, PressAnswer::SigningIn));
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
    answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        last(&store),
        rerun_entry(Some("octocat"), PressAnswer::Done)
    );
    answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(last(&store), rerun_entry(None, PressAnswer::InHand));
}

#[test]
fn a_refused_press_and_one_another_took_in_hand_first_are_kept_as_such() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    let short = scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": false, "pull": true } }).to_string(),
        )],
    ]);
    answered(
        (&config, &store),
        &short,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        last(&store),
        rerun_entry(Some("octocat"), PressAnswer::Refused)
    );
    signed_in_now(&config, &store);
    let raced = Failing {
        fault: Fault::ActionsConflict,
        inner: store.inner,
        ..healthy()
    };
    let answer = answered(
        (&config, &raced),
        &scripted(&[
            token(),
            vec![(
                REPOSITORY,
                200,
                json!({ "permissions": { "push": true } }).to_string(),
            )],
        ]),
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "This was pressed already, and its work is in hand."
    );
    assert_eq!(
        last(&raced),
        rerun_entry(Some("octocat"), PressAnswer::InHand)
    );
}

#[test]
fn a_sign_in_keeps_another_presser_s_until_it_ends_and_opens_for_its_own_presser_alone() {
    let mut config_text = config_text("octocat");
    config_text.push_str(
        "[people.eve]\nchat = { team = \"U0EVE00000\" }\nforge = { \"github.com\" = \"octocat\" }\n",
    );
    let config = load(
        "herald.toml",
        &config_text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let mut others = offer(Confirm::SignIn);
    let pending = |expires| PendingSignIn::new(b"sealed", expires, 5);
    others
        .signing
        .insert("U0ENDED000".to_owned(), pending(NOON));
    let later = NOON.checked_add(SignedDuration::from_mins(5)).unwrap();
    others
        .signing
        .insert("U0LIVE0000".to_owned(), pending(later));
    let store = held(&others);
    signed_in_now(&config, &store);
    let mut kept_in = kept(&store);
    assert_eq!(
        kept_in
            .signing
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [ADA, "U0LIVE0000"]
    );
    let ada = kept_in.signing[ADA].clone();
    kept_in.signing.insert("U0EVE00000".to_owned(), ada);
    let version = pollster::block_on(store.inner.offer(&kept_in.id))
        .unwrap()
        .unwrap()
        .version;
    pollster::block_on(store.inner.put_offer(&kept_in, Some(version))).unwrap();
    let eve = Pressed {
        user: "U0EVE00000".to_owned(),
        ..pressed(Stage::Done)
    };
    let script = scripted(&[token()]);
    let answer = answered((&config, &store), &script, (&eve, NOON), true);
    assert!(
        answer.said.starts_with("Nothing was done: "),
        "{}",
        answer.said
    );
    assert!(script.seen().is_empty(), "{:?}", script.seen());
}

#[test]
fn a_done_press_writes_the_offer_again_only_where_its_sign_in_ended() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    let version = || {
        pollster::block_on(store.inner.offer(&offer(Confirm::SignIn).id))
            .unwrap()
            .unwrap()
            .version
    };
    let before = version();
    let pending = scripted(&[vec![(
        SIGNED,
        200,
        json!({ "error": "authorization_pending" }).to_string(),
    )]]);
    answered(
        (&config, &store),
        &pending,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(version(), before);
    let denied = scripted(&[vec![(
        SIGNED,
        200,
        json!({ "error": "access_denied" }).to_string(),
    )]]);
    answered(
        (&config, &store),
        &denied,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_ne!(version(), before);
    assert!(kept(&store).signing.is_empty());
}

#[test]
fn a_presser_whose_token_reaches_the_write_app_is_refused() {
    let text = config_text("octocat").replace(
        r#"write = { token = { secret = "HERALD_RERUN" } }"#,
        r#"write = { app = "rerun" }"#,
    ) + "[github_apps.rerun]\nclient_id = \"Iv23liRerun\"\nprivate_key = { secret = \"HERALD_RERUN_KEY\" }\n";
    let config = load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    let mut reaching = token();
    reaching[2].2 =
        json!({ "installations": [{ "id": 90, "app_id": 1, "app_slug": "herald-sign-in",
        "client_id": "Iv23liRerun", "permissions": { "metadata": "read" } }] })
        .to_string();
    reaching.truncate(3);
    let answer = answered(
        (&config, &store),
        &scripted(&[reaching]),
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert!(
        answer.said.contains("GitHub App the source writes as"),
        "{}",
        answer.said
    );
    assert_eq!(kept(&store).pressed, None);
}

#[test]
fn a_press_confirmed_by_an_answer_a_sign_in_as_another_and_an_unfinished_one_are_kept_as_such() {
    let config = config("octocat");
    let store = held(&offer(Confirm::Answer));
    answered(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    assert_eq!(last(&store), rerun_entry(None, PressAnswer::Confirming));
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    let pending = scripted(&[vec![(
        SIGNED,
        200,
        json!({ "error": "authorization_pending" }).to_string(),
    )]]);
    answered(
        (&config, &store),
        &pending,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(last(&store), rerun_entry(None, PressAnswer::Unfinished));
    let ada = self::config("ada");
    answered(
        (&ada, &store),
        &scripted(&[token()]),
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        last(&store),
        entry_of("ada", Some("octocat"), PressAnswer::Differs)
    );
}

#[test]
fn a_snooze_of_a_pull_request_the_rule_no_longer_reads_is_refused() {
    let config = config("octocat");
    let elsewhere = Offer {
        target: Target {
            number: 2,
            ..snooze().target
        },
        ..snooze()
    };
    let answer = after_sign_in(
        &config,
        &elsewhere,
        &[token(), granted(false)],
        &snoozing(Stage::Done),
    );
    assert!(
        answer.said.contains("no longer reads this pull request"),
        "{}",
        answer.said
    );
}

#[test]
fn a_done_press_whose_check_right_before_the_call_fails_re_runs_nothing_and_says_why() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    signed_in_now(&config, &store);
    let script = scripted(&[
        token(),
        vec![(
            REPOSITORY,
            200,
            json!({ "permissions": { "push": true } }).to_string(),
        )],
        planned(),
        checked("h9", 1),
    ]);
    let answer = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert!(answer.said.contains("moved to h9"), "{}", answer.said);
    assert!(
        !script.seen().iter().any(|line| line.ends_with(CALL)),
        "{:?}",
        script.seen()
    );
}
