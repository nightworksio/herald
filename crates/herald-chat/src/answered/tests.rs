use herald_core::{Facts, Sent, Step, Waits};
use jiff::SignedDuration;
use lunarlight_chat::{Account, Act, Error, Kind, Posted, Target, Vendor};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::{Secret, SecretText};

use super::{acted, kept, lacking, refusal, sent};

const WAITS: Waits = Waits {
    outage: SignedDuration::from_secs(41),
    limited: SignedDuration::from_secs(43),
};

fn bot() -> Target {
    Target::teams_bot(
        "https://service.example",
        Secret::stand_in("TOKEN"),
        "19:a@thread.tacv2",
    )
    .unwrap()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body.as_bytes().to_vec())
}

fn read(status: u16, body: &str) -> Sent {
    sent(bot().read(&answer(status, body)), WAITS)
}

fn refused(said: &str) -> Sent {
    Sent::Refused(said.to_owned())
}

#[test]
fn an_answer_that_took_it_records_the_message_its_thread_and_its_permalink() {
    assert_eq!(
        read(201, r#"{"id":"1:9"}"#),
        Sent::Landed(Facts {
            message: Some("1:9".to_owned()),
            ..Facts::default()
        })
    );
    assert_eq!(read(200, "{}"), Sent::Landed(Facts::default()));
    let threaded = Posted::kept_in_thread(Vendor::Discord, "7", "8");
    assert_eq!(
        sent(threaded, WAITS),
        Sent::Landed(Facts {
            message: Some("7".to_owned()),
            thread: Some("8".to_owned()),
            permalink: None,
        })
    );
    let room = Target::matrix("https://matrix.example", Secret::stand_in("TOKEN"), "!r:e").unwrap();
    assert_eq!(
        sent(room.read(&answer(200, r#"{"event_id":"$e"}"#)), WAITS),
        Sent::Landed(Facts {
            message: Some("$e".to_owned()),
            thread: None,
            permalink: Some("https://matrix.to/#/%21r%3Ae/%24e".to_owned()),
        })
    );
}

#[test]
fn a_limit_and_an_outage_wait_as_named_or_else_as_the_config_says() {
    for (status, body, wait) in [
        (429, "", WAITS.limited),
        (500, "", WAITS.outage),
        (501, "", WAITS.outage),
        (412, "", WAITS.outage),
        (
            503,
            r#"{"error":{"code":"ConversationNotFound"}}"#,
            WAITS.outage,
        ),
        (
            429,
            r#"{"error":{"code":"ConversationNotFound"}}"#,
            WAITS.limited,
        ),
    ] {
        assert_eq!(
            read(status, body),
            Sent::RetryAfter(wait),
            "{status} {body}"
        );
    }
    for status in [412, 429, 503] {
        let mut named = answer(status, "");
        named.headers.add("Retry-After", SecretText::plain("9"));
        assert_eq!(
            sent(bot().read(&named), WAITS),
            Sent::RetryAfter(SignedDuration::from_secs(9)),
            "{status}"
        );
    }
}

#[test]
fn a_limit_answered_with_a_success_waits_as_the_config_says() {
    let slack = Target::slack(Secret::stand_in("TOKEN"), "C0123").unwrap();
    let limited = slack.read(&answer(200, r#"{"ok":false,"error":"ratelimited"}"#));
    assert_eq!(sent(limited, WAITS), Sent::RetryAfter(WAITS.limited));
}

#[test]
fn a_refusal_answered_with_a_success_says_what_the_vendor_said_and_what_the_token_lacks() {
    let slack = Target::slack(Secret::stand_in("TOKEN"), "C0123").unwrap();
    for (status, body, said) in [
        (
            200,
            r#"{"ok":false,"error":"not_in_channel"}"#,
            "Slack refused it: not_in_channel",
        ),
        (
            200,
            r#"{"ok":false,"error":"missing_scope","needed":"chat:write"}"#,
            "Slack refused it: missing_scope, as the token lacks chat:write",
        ),
        (
            400,
            r#"{"ok":false,"error":"missing_scope","needed":"chat:write"}"#,
            "Slack refused it with 400: missing_scope, as the token lacks chat:write",
        ),
        (200, r#"{"ok":false}"#, "Slack's answer could not be read"),
    ] {
        assert_eq!(
            sent(slack.read(&answer(status, body)), WAITS),
            refused(said)
        );
    }
}

#[test]
fn a_refusal_says_the_status_what_the_vendor_said_and_what_may_be_done() {
    for (status, body, said) in [
        (
            400,
            r#"{"error":{"code":"BadSyntax","message":" Bad  card "}}"#,
            "Microsoft Teams refused it with 400: BadSyntax: Bad  card".to_owned(),
        ),
        (
            400,
            r#"{"error":{"code":"BadSyntax"}}"#,
            "Microsoft Teams refused it with 400: BadSyntax".to_owned(),
        ),
        (
            400,
            r#"{"error":{"message":"Bad card"}}"#,
            "Microsoft Teams refused it with 400: Bad card".to_owned(),
        ),
        (
            403,
            r#"{"error":{"code":"BotNotInConversationRoster","message":"m"}}"#,
            "Microsoft Teams refused it with 403: BotNotInConversationRoster: m; check what herald's credential is allowed to do there".to_owned(),
        ),
        (
            404,
            " no such page ",
            "Microsoft Teams refused it with 404: no such page; check the names and ids the config gives".to_owned(),
        ),
        (
            413,
            "",
            "Microsoft Teams refused it with 413".to_owned(),
        ),
    ] {
        assert_eq!(read(status, body), refused(&said));
    }
    assert_eq!(
        read(400, &"é".repeat(250)),
        refused(&format!(
            "Microsoft Teams refused it with 400: {}",
            "é".repeat(200)
        ))
    );
}

#[test]
fn a_code_that_is_a_number_is_said_as_one_phrase_with_what_the_step_lacked_after_it() {
    let discord = Target::discord(Secret::stand_in("TOKEN"), "1").unwrap();
    let refused = |body: &str| discord.read(&answer(403, body)).unwrap_err();
    let numbered = refused(r#"{"code":50013,"message":"Missing Permissions"}"#);
    let remedy = "; check what herald's credential is allowed to do there";
    assert_eq!(
        refusal(&numbered),
        format!("Discord refused it with 403: 50013 Missing Permissions{remedy}")
    );
    assert_eq!(
        lacking(&numbered, "herald cannot post"),
        format!(
            "Discord refused it with 403: 50013 Missing Permissions: herald cannot post{remedy}"
        )
    );
    assert_eq!(
        refusal(&refused(r#"{"code":0}"#)),
        format!("Discord refused it with 403: 0{remedy}")
    );
}

#[test]
fn an_answer_that_took_the_request_and_cannot_be_read_says_so() {
    let discord = Target::discord(Secret::stand_in("TOKEN"), "1").unwrap();
    let account = Account::kept(Vendor::Discord, "2").unwrap();
    let read = |status: u16| {
        refusal(
            &discord
                .read_history(&account, &answer(status, "{}"))
                .unwrap_err(),
        )
    };
    assert_eq!(read(200), "Discord's answer could not be read");
    assert_eq!(read(299), "Discord's answer could not be read");
    assert_eq!(read(300), "Discord refused it with 300: {}");
}

#[test]
fn a_request_not_written_is_refused_as_lunarlight_says_it() {
    let unwritten: Error = Target::teams_webhook(Secret::stand_in("HOOK")).unwrap_err();
    assert_eq!(unwritten.reason(), Kind::BadUrl);
    assert_eq!(refusal(&unwritten), unwritten.to_string());
    assert_eq!(
        sent(Err(unwritten.clone()), WAITS),
        Sent::Refused(unwritten.to_string())
    );
}

#[test]
fn a_recorded_id_names_a_message_unless_it_steps_through_a_path_or_is_not_the_vendor_s() {
    assert_eq!(
        kept(Vendor::Teams, "1:9", "message's id").unwrap().id(),
        Some("1:9")
    );
    for id in ["", ".", ".."] {
        assert_eq!(
            kept(Vendor::Teams, id, "message's id")
                .unwrap_err()
                .to_string(),
            "the message's id is empty or a dot segment, which names nothing in a URL path, so this step is not taken"
        );
    }
    assert_eq!(
        kept(Vendor::Teams, "a b", "message's id")
            .unwrap_err()
            .to_string(),
        "Microsoft Teams: an id is not one the vendor gives or writes"
    );
}

#[test]
fn a_deletion_lands_where_the_message_is_already_gone_and_no_other_step_does() {
    let read = |step: &Step, act: Act, status: u16| {
        acted(step, bot().read_act(act, &answer(status, "")), WAITS)
    };
    let landed = Sent::Landed(Facts::default());
    for status in [200, 204, 404, 410] {
        assert_eq!(
            read(&Step::Delete(1), Act::Delete, status),
            landed,
            "{status}"
        );
    }
    assert_eq!(
        read(&Step::Delete(1), Act::Delete, 400),
        refused("Microsoft Teams refused it with 400")
    );
    assert_eq!(
        read(&Step::Delete(1), Act::Delete, 429),
        Sent::RetryAfter(WAITS.limited)
    );
    let gone: Result<(), Error> = Err(bot().read(&answer(410, "")).unwrap_err());
    assert_eq!(
        acted(&Step::Pin, gone, WAITS),
        refused("Microsoft Teams refused it with 410")
    );
}
