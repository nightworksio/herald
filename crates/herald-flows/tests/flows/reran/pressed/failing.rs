//! A press whose sign-in, check or step fails: said to the presser, the
//! step not taken, and the trouble left for the log where herald could not
//! answer (ADR-0098).

use super::*;

/// A host that signs as the fake one does and seals nothing.
struct Unsealing;

impl herald_ports::Signer for Unsealing {
    async fn sign(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &herald_ports::Secret,
        message: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &herald_ports::Secret,
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.public(algorithm, key).await
    }
}

/// What `answer` says starts with `said`, and it carries no button.
fn starts(said: &str, answer: &Answer) {
    assert!(answer.said.starts_with(said), "{said}: {answer:?}");
    assert_eq!(answer.button, None);
}

/// `offer` held, a sign-in started over it, and a Done press answered by
/// `parts`, the store faulted by `fault` from the Done press on.
fn faulted_done(config: &Config, offer: &Offer, parts: &[Answers], fault: Fault) -> Answer {
    let store = held(offer);
    let stage = |stage| pressed_at(&snoozing(Stage::Done), stage);
    let press = if offer.verb == Verb::Snooze {
        stage
    } else {
        |stage| pressed_at(&pressed(Stage::Done), stage)
    };
    answered(
        (config, &store),
        &scripted(&[device()]),
        (&press(Stage::Pressed), NOON),
        true,
    );
    let faulted = Failing {
        fault,
        inner: store.inner,
        ..healthy()
    };
    answered(
        (config, &faulted),
        &scripted(parts),
        (&press(Stage::Done), NOON),
        true,
    )
}

#[test]
fn each_check_a_done_press_fails_is_said_and_takes_no_step() {
    let config = config("octocat");
    let done = pressed(Stage::Done);
    let denied = vec![(SIGNED, 200, json!({ "error": "access_denied" }).to_string())];
    starts(
        "Nothing was done: ",
        &after_sign_in(&config, &offer(Confirm::SignIn), &[denied], &done),
    );
    let broken = vec![(SIGNED, 500, String::new())];
    starts(
        "Nothing was done: ",
        &after_sign_in(&config, &offer(Confirm::SignIn), &[broken], &done),
    );
    let unknown = signed_in()
        .into_iter()
        .skip(2)
        .map(|(path, status, body)| {
            if path == super::super::USER {
                (path, 500, String::new())
            } else {
                (path, status, body)
            }
        })
        .collect();
    starts(
        "Nothing was done: ",
        &after_sign_in(&config, &offer(Confirm::SignIn), &[unknown], &done),
    );
    let unread = vec![(REPOSITORY, 500, String::new())];
    starts(
        "Nothing was done: ",
        &after_sign_in(&config, &offer(Confirm::SignIn), &[token(), unread], &done),
    );
    let unplanned = Offer {
        target: Target {
            head: Some("h9".to_owned()),
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    };
    starts(
        "Nothing was done: the plan no longer holds this job",
        &after_sign_in(
            &config,
            &unplanned,
            &[token(), granted(true), planned()],
            &done,
        ),
    );
    let declined = after_sign_in(
        &config,
        &offer(Confirm::SignIn),
        &[
            token(),
            granted(true),
            planned(),
            checked("h1", 1),
            vec![(CALL, 403, String::new())],
        ],
        &done,
    );
    starts(
        "Nothing was done: the forge refused the re\\-run with 403",
        &declined,
    );
}

#[test]
fn a_done_press_whose_offer_names_no_step_or_source_takes_none() {
    let config = config("octocat");
    let done = pressed(Stage::Done);
    let jobless = Offer {
        target: Target {
            job: None,
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    };
    starts(
        "Nothing was done: the rule that offered it no longer reads",
        &after_sign_in(&config, &jobless, &[token(), granted(true)], &done),
    );
    let lengthless = Offer {
        snoozes: None,
        ..snooze()
    };
    starts(
        "Nothing was done: the rule that offered it no longer reads",
        &after_sign_in(
            &config,
            &lengthless,
            &[token(), granted(true)],
            &snoozing(Stage::Done),
        ),
    );
    let ruleless = Offer {
        target: Target {
            rule: None,
            ..snooze().target
        },
        ..snooze()
    };
    starts(
        "Nothing was done: the rule that offered it no longer reads",
        &after_sign_in(
            &config,
            &ruleless,
            &[token(), granted(false)],
            &snoozing(Stage::Done),
        ),
    );
    let sourceless = Offer {
        target: Target {
            source: None,
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    };
    let store = held(&sourceless);
    starts(
        "Nothing was done: the source the post",
        &answered(
            (&config, &store),
            &Script::default(),
            (&pressed(Stage::Pressed), NOON),
            true,
        ),
    );
    let store = held(&offer(Confirm::SignIn));
    let refused = scripted(&[vec![(DEVICE, 500, String::new())]]);
    starts(
        "Nothing was done: ",
        &answered(
            (&config, &store),
            &refused,
            (&pressed(Stage::Pressed), NOON),
            true,
        ),
    );
}

#[test]
fn a_sign_in_that_cannot_be_kept_or_opened_is_answered_as_unavailable() {
    let config = config("octocat");
    let unavailable = |answer: &Answer, trouble: &str| {
        assert_eq!(
            answer.said,
            "herald could not answer just now; try again later."
        );
        assert!(
            answer
                .trouble
                .as_deref()
                .is_some_and(|said| said.starts_with(trouble)),
            "{trouble}: {answer:?}"
        );
    };
    let store = held(&offer(Confirm::SignIn));
    let keyless = answered_by(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        (Some(FakeSecrets::default()), &FakeSigner),
    );
    unavailable(&keyless, "the destination's credential could not be read");
    let unsealed = answered_by(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        (Some(secrets()), &Unsealing),
    );
    unavailable(&unsealed, "the sign-in could not be sealed");
    let conflicting = Failing {
        fault: Fault::ActionsConflict,
        inner: store.inner,
        ..healthy()
    };
    let lost = answered(
        (&config, &conflicting),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    unavailable(&lost, "another press wrote the offer first");
    for sealed in ["not base64!", "c2VhbGVk"] {
        let mut kept_in = offer(Confirm::SignIn);
        kept_in.signing.insert(
            ADA.to_owned(),
            herald_core::PendingSignIn {
                sealed: sealed.to_owned(),
                expires: NOON.checked_add(SignedDuration::from_mins(5)).unwrap(),
                interval: 5,
            },
        );
        let store = held(&kept_in);
        let opened = answered(
            (&config, &store),
            &Script::default(),
            (&pressed(Stage::Done), NOON),
            true,
        );
        assert!(opened.said.starts_with("Nothing was done: "), "{opened:?}");
    }
    let store = held(&offer(Confirm::SignIn));
    answered(
        (&config, &store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let keyless = answered_by(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Done), NOON),
        (Some(FakeSecrets::default()), &FakeSigner),
    );
    assert!(
        keyless
            .said
            .starts_with("Nothing was done: the destination"),
        "{keyless:?}"
    );
}

#[test]
fn a_snooze_or_a_press_taken_in_hand_that_cannot_be_written_takes_no_step() {
    let config = config("octocat");
    let writer = || vec![token(), granted(true)];
    for (fault, said) in [
        (
            Fault::ReadsSnoozes,
            "Nothing was done: the snooze could not be read",
        ),
        (
            Fault::WritesSnoozes,
            "Nothing was done: the snooze could not be written",
        ),
        (
            Fault::SnoozesConflict,
            "Nothing was done: another press snoozed it first",
        ),
        (
            Fault::WritesActions,
            "This was pressed already, and its work is in hand.",
        ),
    ] {
        let answer = faulted_done(&config, &snooze(), &writer(), fault);
        assert!(answer.said.starts_with(said), "{fault:?}: {answer:?}");
    }
}

#[test]
fn a_re_run_whose_answer_is_lost_is_never_asked_for_again() {
    let config = config("octocat");
    let lost = after_sign_in(
        &config,
        &offer(Confirm::SignIn),
        &[
            token(),
            granted(true),
            planned(),
            checked("h1", 1),
            vec![(CALL, 502, String::new())],
            super::super::job_read(1, "failure"),
        ],
        &pressed(Stage::Done),
    );
    assert!(
        lost.said
            .starts_with("Nothing was done: herald could not settle what the call came to"),
        "{lost:?}"
    );
}

#[test]
fn a_sign_in_whose_token_cannot_be_revoked_says_so_for_the_log() {
    use super::super::revoked::{DEVICE, INFO, REVOKE, SIGNED, USER};
    let text = config_text("ada")
        .replace(
            "kind = \"github\"\nrepository = \"o/open\"",
            "kind = \"gitlab\"\nrepository = \"g/open\"",
        )
        .replace("\"github.com\" = \"ada\"", "\"gitlab.com\" = \"ada\"");
    let config = load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let lab = Offer {
        target: Target {
            host: "gitlab.com".to_owned(),
            repository: "g/open".to_owned(),
            ..offer(Confirm::SignIn).target
        },
        ..offer(Confirm::SignIn)
    };
    let store = held(&lab);
    let device = vec![(
        DEVICE,
        200,
        json!({ "device_code": "device-value", "user_code": "WDJB-MJHT",
            "verification_uri": "https://gitlab.com/oauth/device", "expires_in": 900 })
        .to_string(),
    )];
    answered(
        (&config, &store),
        &scripted(&[device]),
        (&pressed(Stage::Pressed), NOON),
        true,
    );
    let script = scripted(&[vec![
        (
            SIGNED,
            200,
            json!({ "access_token": "operator-value" }).to_string(),
        ),
        (USER, 200, json!({ "username": "maintainer" }).to_string()),
        (INFO, 200, json!({ "scope": ["read_api"] }).to_string()),
        (REVOKE, 500, String::new()),
    ]]);
    let answer = answered(
        (&config, &store),
        &script,
        (&pressed(Stage::Done), NOON),
        true,
    );
    assert_eq!(
        answer.said,
        "You signed in as maintainer, not as the person herald knows you as; nothing was done."
    );
    assert!(
        answer
            .trouble
            .as_deref()
            .is_some_and(|trouble| trouble.starts_with("the presser's token was not revoked: ")),
        "{answer:?}"
    );
}

#[test]
fn a_source_writing_as_an_app_keeps_that_app_s_token_from_signing_a_press_in() {
    let text = config_text("ada").replace(
        "write = { token = { secret = \"HERALD_RERUN\" } }",
        "write = { app = \"rerun\" }",
    ) + "[github_apps.rerun]\nclient_id = \"Iv23liRerun\"\nprivate_key = { secret = \"HERALD_RERUN_KEY\" }\n";
    let config = load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let answer = after_sign_in(
        &config,
        &offer(Confirm::SignIn),
        &[token()],
        &pressed(Stage::Done),
    );
    assert_eq!(
        answer.said,
        "You signed in as octocat, not as the person herald knows you as; nothing was done."
    );
}

/// A host that seals as the fake one does and opens every sealed value to
/// bytes that are no UTF-8.
struct Garbling;

impl herald_ports::Signer for Garbling {
    async fn sign(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &herald_ports::Secret,
        message: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: herald_ports::Algorithm,
        key: &herald_ports::Secret,
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.public(algorithm, key).await
    }

    async fn seal(
        &self,
        key: &herald_ports::Secret,
        sealing: herald_ports::Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        FakeSigner.seal(key, sealing, plain).await
    }

    async fn open(
        &self,
        _key: &herald_ports::Secret,
        _sealing: herald_ports::Sealing<'_>,
        _sealed: &[u8],
    ) -> Result<Vec<u8>, herald_ports::CryptoError> {
        Ok(vec![0xff])
    }
}

#[test]
fn a_sign_in_kept_that_opens_to_no_text_takes_no_step() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    let garbled = |stage| {
        answered_by(
            (&config, &store),
            &scripted(&[device()]),
            (&pressed(stage), NOON),
            (Some(secrets()), &Garbling),
        )
    };
    assert!(garbled(Stage::Pressed).button.is_some());
    starts(
        "Nothing was done: the sign\\-in kept opens to no text.",
        &garbled(Stage::Done),
    );
}

#[test]
fn a_done_press_whose_pull_requests_cannot_be_read_takes_no_step() {
    let config = config("octocat");
    let rerun = faulted_done(
        &config,
        &offer(Confirm::SignIn),
        &[token(), granted(true)],
        Fault::ListsPulls,
    );
    let unread = "Nothing was done: the store could not be reached\\: broken.";
    starts(unread, &rerun);
    let snooze = faulted_done(
        &config,
        &snooze(),
        &[token(), granted(false)],
        Fault::ListsPulls,
    );
    starts(unread, &snooze);
}

#[test]
fn a_snooze_whose_rule_reads_a_source_the_run_does_not_reach_takes_no_step() {
    let prepared = config("octocat");
    let text = config_text("octocat")
        .replace(
            "[views.kept]\nsources = [\"open\"]",
            "[sources.other]\nkind = \"github\"\nrepository = \"o/other\"\ntoken = { secret = \"HERALD_GITHUB_TOKEN\" }\n[views.kept]\nsources = [\"open\", \"other\"]",
        );
    let config = load(
        "herald.toml",
        &text,
        &|_| Err("no file".to_owned()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let store = held(&snooze());
    let over = |script: &Script, stage| {
        answered_over(
            ((&prepared, &config), &store),
            script,
            (&snoozing(stage), NOON),
            (Some(secrets()), &FakeSigner),
        )
    };
    assert!(
        over(&scripted(&[device()]), Stage::Pressed)
            .button
            .is_some()
    );
    starts(
        "Nothing was done: the view reads a source this run does not poll",
        &over(&scripted(&[token(), granted(false)]), Stage::Done),
    );
}
