//! A press herald is unsure of is refused in plain words with no write
//! credential read: a read that fails, a presser the operator names no
//! login for, a sign-in as another login, a role below the least, an
//! expired offer, a store that keeps no records (ADR-0098 decision 9).

use super::*;

const WRITE: &str = "HERALD_RERUN";

/// The answer to `pressed` at `at`, and whether it asked for the write
/// credential.
fn wrote(
    (config, store): (&Config, &Failing),
    script: &Script,
    (pressed, at): (&Pressed, Timestamp),
) -> (Answer, bool) {
    let held = secrets();
    let seen = held.clone();
    let answer = answered_by(
        (config, store),
        script,
        (pressed, at),
        (Some(held), &FakeSigner),
    );
    (answer, seen.asked().iter().any(|name| name == WRITE))
}

/// The Done press answered by `answers`, after the press that started its
/// sign-in, which asked for no write credential.
fn done_after(config: &Config, store: &Failing, answers: &[Answers]) -> (Answer, bool) {
    let (_, read) = wrote(
        (config, store),
        &scripted(&[device()]),
        (&pressed(Stage::Pressed), NOON),
    );
    assert!(!read);
    wrote(
        (config, store),
        &scripted(answers),
        (&pressed(Stage::Done), NOON),
    )
}

fn role(status: u16, push: bool) -> Answers {
    vec![(
        REPOSITORY,
        status,
        json!({ "permissions": { "push": push, "pull": true } }).to_string(),
    )]
}

#[test]
fn each_press_herald_is_unsure_of_is_refused_with_no_write_credential_read() {
    let config = config("octocat");
    let store = held(&offer(Confirm::SignIn));
    let (failed, read) = done_after(&config, &store, &[token(), role(500, true)]);
    assert!(failed.said.starts_with("Nothing was done: "), "{failed:?}");
    assert!(!read);
    let unread = Failing {
        fault: Fault::ReadsActions,
        inner: held(&offer(Confirm::SignIn)).inner,
        ..healthy()
    };
    let (failed, read) = wrote(
        (&config, &unread),
        &Script::default(),
        (&pressed(Stage::Pressed), NOON),
    );
    assert!(
        failed
            .trouble
            .as_deref()
            .is_some_and(|why| why.starts_with("its offer could not be read")),
        "{failed:?}"
    );
    assert!(!read);
    let stranger = Pressed {
        user: "U0BOB00000".to_owned(),
        ..pressed(Stage::Pressed)
    };
    let (unknown, read) = wrote((&config, &store), &Script::default(), (&stranger, NOON));
    assert_eq!(
        unknown.said,
        "herald does not know who you are on github\\.com; ask the operator to add you."
    );
    assert!(!read);
    let (other, read) = done_after(&self::config("ada"), &store, &[token()]);
    assert!(
        other.said.starts_with("You signed in as octocat"),
        "{other:?}"
    );
    assert!(!read);
    let (short, read) = done_after(&config, &store, &[token(), role(200, false)]);
    assert!(short.said.contains("which you do not hold"), "{short:?}");
    assert!(!read);
    let (ended, read) = wrote(
        (&config, &store),
        &Script::default(),
        (&pressed(Stage::Pressed), offer(Confirm::SignIn).expires),
    );
    assert_eq!(
        ended.said,
        "This button does nothing now: the offer has ended."
    );
    assert!(!read);
    let recordless = Failing {
        fault: Fault::KeepsNoActions,
        ..healthy()
    };
    let (unkept, read) = wrote(
        (&config, &recordless),
        &Script::default(),
        (&pressed(Stage::Pressed), NOON),
    );
    assert_eq!(
        unkept.trouble.as_deref(),
        Some("the store keeps no offer a press could name")
    );
    assert!(!read);
    assert_eq!(kept(&store).pressed, None);
    let (rerun, read) = done_after(
        &config,
        &store,
        &[
            token(),
            role(200, true),
            planned(),
            checked("h1", 1),
            vec![(CALL, 201, String::new())],
        ],
    );
    assert_eq!(rerun.said, "The job 420 of o\\/open#1 is re-run.");
    assert!(read);
}
