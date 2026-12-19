//! Every way an SMTP session ends, and a destination by SMTP read from its
//! table: sign-ins refused or deferred, answers out of turn, a probe's
//! findings, and Google's token.

use herald_core::{Delivery, Facts, Sent};
use herald_dest_email::{
    Addresses, Addressing, DestinationOptions, EXCHANGE, Email, EmailKind, GRAPH_NOTE, LONGER,
    Login, RouteOptions, Smtp, port,
};
use herald_kinds::{DestinationConfig, DestinationKind, Placed, Probe, Probing, Reach, Recorded};
use herald_oauth::microsoft::Cloud;
use herald_ports::Opening;
use herald_testing::{FakeSigner, ScriptedHttp, ScriptedStreams};
use lunarlight_http::{Headers, Response};
use lunarlight_mail::{Mailbox, Mechanism, Recipients};
use lunarlight_secret::Secret;
use serde_json::json;

use crate::common::{
    addressed, body, dial, email_through, field, mailbox, minted, named, now, token, undeclared_by,
};
use crate::smtp::{
    GREETED, OFFERS, OK, UNREADABLE, decoded, microsoft, password, plain, sent_through, server,
    session,
};

fn login() -> Login {
    Login::Password {
        mechanism: Mechanism::Login,
        username: "herald".to_owned(),
        password: password(),
    }
}

fn refused(why: &str) -> Sent {
    Sent::Refused(why.to_owned())
}

#[test]
fn a_password_plain_cannot_carry_is_refused_before_any_connection() {
    let held = Login::Password {
        mechanism: Mechanism::Plain,
        username: "herald".to_owned(),
        password: Secret::named("SMTP_PASSWORD", "va\0lue"),
    };
    let (sent, kept) = session(server(Opening::Tls, held), &[]);
    assert_eq!(
        sent,
        refused("the user name or the password holds a character its mechanism cannot carry")
    );
    assert_eq!(kept, [] as [String; 0]);
}

#[test]
fn a_reply_sent_before_herald_asked_for_it_ends_the_session() {
    let early = format!("{GREETED}{OFFERS}");
    let (sent, kept) = session(server(Opening::Tls, plain()), &[&early, "221\r\n"]);
    assert_eq!(
        sent,
        refused("the SMTP server sent a reply nothing asked for")
    );
    assert_eq!(kept, ["open smtp.example.org:465 Tls", "closed"]);
}

#[test]
fn each_answer_out_of_turn_ends_the_session_named_by_its_stage() {
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[GREETED, "502 5.5.1 no\r\n", "221\r\n"],
    );
    assert_eq!(
        sent,
        refused("the SMTP server answered EHLO, answering 502 5.5.1")
    );
    let (sent, _) = session(server(Opening::Tls, plain()), &[GREETED, "250x\r\n"]);
    assert_eq!(sent, refused(UNREADABLE));
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, OFFERS, "HTTP/1.1 400\r\n"],
    );
    assert_eq!(sent, refused(UNREADABLE));
    assert!(kept[2].starts_with("C: AUTH PLAIN "), "{kept:?}");
    let (sent, _) = session(
        server(Opening::Tls, login()),
        &[GREETED, OFFERS, "535 5.7.8\r\n", "221\r\n"],
    );
    assert_eq!(
        sent,
        refused("the SMTP server refused herald's sign-in, answering 535 5.7.8")
    );
    let (sent, _) = session(
        server(Opening::Tls, login()),
        &[GREETED, OFFERS, "334 \r\n", "535 5.7.8\r\n", "221\r\n"],
    );
    assert_eq!(
        sent,
        refused("the SMTP server refused herald's sign-in, answering 535 5.7.8")
    );
    let mut long = vec![b'2'; 3_000];
    long.extend_from_slice(b"\r\n");
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[&String::from_utf8(long).unwrap()],
    );
    assert_eq!(sent, refused(LONGER));
    assert_eq!(
        LONGER,
        "the SMTP server answered with a reply longer than herald reads"
    );
}

#[test]
fn a_refusal_of_the_greeting_starttls_mail_from_or_data_is_named_by_its_stage() {
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &["554 5.3.2 busy\r\n", "221\r\n"],
    );
    assert_eq!(
        sent,
        refused("the SMTP server greeted herald, answering 554 5.3.2")
    );
    let (sent, _) = session(
        server(Opening::StartTls, plain()),
        &[
            GREETED,
            "250-smtp.example.org\r\n250 STARTTLS\r\n",
            "501 5.5.4 no\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        refused("the SMTP server answered STARTTLS, answering 501 5.5.4")
    );
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "235\r\n",
            OK,
            OK,
            OK,
            OK,
            OK,
            "554 5.3.4 no\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        refused("the SMTP server answered DATA, answering 554 5.3.4")
    );
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[GREETED, OFFERS, "235\r\n", "550 5.7.1 no\r\n", "221\r\n"],
    );
    assert_eq!(
        sent,
        refused("the SMTP server answered MAIL FROM, answering 550 5.7.1")
    );
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "235\r\n",
            OK,
            OK,
            OK,
            OK,
            OK,
            "354\r\n",
            "554 5.7.1 no\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        refused("the SMTP server answered the message, answering 554 5.7.1")
    );
}

#[test]
fn a_reply_read_in_pieces_is_read_whole() {
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[
            "220 smtp.exam",
            "ple.org ESMTP\r\n",
            OFFERS,
            "235\r\n",
            OK,
            OK,
            OK,
            OK,
            OK,
            "354\r\n",
            OK,
            "221\r\n",
        ],
    );
    assert_eq!(sent, Sent::Landed(Facts::default()));
}

#[test]
fn a_greeting_no_server_takes_sends_nothing_and_probes_nothing() {
    const GREETS: &str =
        "the name the client greets with is neither a host name nor an address literal";
    let smtp = Smtp::new(
        "smtp.example.org",
        port(Opening::Tls),
        Opening::Tls,
        "not a host",
        plain(),
    );
    let email = email_through(smtp);
    let streams = ScriptedStreams::new(&[]);
    assert_eq!(
        sent_through(&email, &streams, &ScriptedHttp::new(Vec::new())),
        refused(GREETS)
    );
    assert_eq!(
        probed(&email, &streams, &ScriptedHttp::new(Vec::new())),
        [Probe::Credential(GREETS.to_owned())]
    );
    assert_eq!(streams.kept(), [] as [String; 0]);
}

#[test]
fn a_session_reads_the_whole_answer_to_quit_before_the_next_session_is_greeted() {
    let streams = ScriptedStreams::new(&[
        GREETED,
        "502 5.5.1 no\r\n",
        "22",
        "1\r\n",
        "554 5.3.2 busy\r\n",
        "221\r\n",
    ]);
    let email = email_through(server(Opening::Tls, plain()));
    let http = ScriptedHttp::new(Vec::new());
    assert_eq!(
        sent_through(&email, &streams, &http),
        refused("the SMTP server answered EHLO, answering 502 5.5.1")
    );
    assert_eq!(
        sent_through(&email, &streams, &http),
        refused("the SMTP server greeted herald, answering 554 5.3.2")
    );
}

#[test]
fn a_plain_session_signs_in_without_tls() {
    let (sent, kept) = session(
        server(Opening::Plain, plain()),
        &[
            GREETED, OFFERS, "235\r\n", OK, OK, OK, OK, OK, "354\r\n", OK, "221\r\n",
        ],
    );
    assert_eq!(sent, Sent::Landed(Facts::default()));
    assert!(kept[2].starts_with("C: AUTH PLAIN "), "{kept:?}");
}

#[test]
fn xoauth2_answers_a_refusal_challenge_with_an_empty_line_and_reads_the_refusal() {
    let streams = ScriptedStreams::new(&[
        GREETED,
        "250-smtp.office365.com\r\n250 STARTTLS\r\n",
        "220 go\r\n",
        OFFERS,
        "334 eyJzdGF0dXMiOiI0MDEifQ==\r\n",
        "535 5.7.3\r\n",
        "221\r\n",
    ]);
    let http = ScriptedHttp::new(vec![token(3600)]);
    let email = email_through(microsoft(Cloud::Public, EXCHANGE));
    assert_eq!(
        sent_through(&email, &streams, &http),
        refused("the SMTP server refused herald's sign-in, answering 535 5.7.3")
    );
    assert_eq!(
        undeclared_by(
            &http.requests(),
            &[("transport", "smtp"), ("oauth", "microsoft")]
        ),
        Vec::<String>::new()
    );
    let kept = streams.kept();
    assert_eq!(kept[6], "C: \r\n");
}

#[test]
fn an_address_beyond_ascii_needs_a_server_offering_smtputf8() {
    let from = Mailbox::parse_utf8("dörte@example.org").unwrap();
    let addressing = Addressing {
        from,
        reply_to: None,
        recipients: named(),
        most: 262_144,
    };
    let email = Email::new(addressing, server(Opening::Tls, plain()));
    let streams = ScriptedStreams::new(&[GREETED, OFFERS, "235\r\n", "221\r\n"]);
    assert_eq!(
        sent_through(&email, &streams, &ScriptedHttp::new(Vec::new())),
        refused(
            "the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)"
        )
    );
    let offered = "250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SMTPUTF8\r\n";
    let streams = ScriptedStreams::new(&[GREETED, offered, "235\r\n", "500 5.5.2\r\n", "221\r\n"]);
    sent_through(&email, &streams, &ScriptedHttp::new(Vec::new()));
    assert!(
        streams
            .kept()
            .contains(&"C: MAIL FROM:<dörte@example.org> SMTPUTF8\r\n".to_owned()),
        "{:?}",
        streams.kept()
    );
}

#[test]
fn a_recipient_beyond_ascii_alone_needs_smtputf8_and_ascii_addresses_do_not() {
    let recipients = Recipients::new(
        vec![
            mailbox("ops@example.org"),
            Mailbox::parse_utf8("jörg@example.org").unwrap(),
        ],
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    let email = Email::new(addressed(recipients), server(Opening::Tls, plain()));
    let streams = ScriptedStreams::new(&[GREETED, OFFERS, "235\r\n", "221\r\n"]);
    assert_eq!(
        sent_through(&email, &streams, &ScriptedHttp::new(Vec::new())),
        refused(
            "the SMTP server does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)"
        )
    );
    let offered = "250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SMTPUTF8\r\n";
    let (_, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, offered, "235\r\n", "500 5.5.2\r\n", "221\r\n"],
    );
    assert!(
        kept.contains(&"C: MAIL FROM:<releases@example.org>\r\n".to_owned()),
        "{kept:?}"
    );
}

fn probed(email: &Email, streams: &ScriptedStreams, http: &ScriptedHttp) -> Vec<Probe> {
    pollster::block_on(email.probe(
        http,
        &Delivery::default(),
        Probing {
            recorded: Recorded::Kept,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            signer: &FakeSigner,
            streams,
        },
    ))
}

#[test]
fn a_probe_names_a_refused_sign_in_a_deferral_and_a_token_it_could_not_get() {
    let email = email_through(server(Opening::Tls, plain()));
    let none = ScriptedHttp::new(Vec::new());
    let streams = ScriptedStreams::new(&[GREETED, OFFERS, "535 5.7.8\r\n", "221\r\n"]);
    assert_eq!(
        probed(&email, &streams, &none),
        [Probe::Credential(
            "the SMTP server refused herald's sign-in, answering 535 5.7.8".to_owned()
        )]
    );
    let streams = ScriptedStreams::new(&[GREETED, OFFERS, "454 4.7.0\r\n", "221\r\n"]);
    assert_eq!(
        probed(&email, &streams, &none),
        [Probe::Credential(
            "the SMTP server asked herald to wait 5s".to_owned()
        )]
    );
    let app = email_through(microsoft(Cloud::Public, EXCHANGE));
    let refusing = ScriptedHttp::new(vec![Response::new(
        401,
        Headers::new(),
        br#"{"error":"invalid_client"}"#.to_vec(),
    )]);
    let unsigned = probed(&app, &ScriptedStreams::new(&[]), &refusing);
    let [Probe::Credential(why)] = unsigned.as_slice() else {
        panic!("a refused sign-in is taken")
    };
    assert!(why.starts_with("Microsoft's sign-in service"), "{why}");
    let unanswered = probed(&app, &ScriptedStreams::new(&[]), &none);
    let [Probe::Credential(why)] = unanswered.as_slice() else {
        panic!("an unanswered sign-in is taken")
    };
    assert_eq!(
        why,
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token did not answer in time: no answer is scripted"
    );
}

#[test]
fn a_destination_by_smtp_is_itself_alone_and_declines_no_http_answer() {
    let smtp = server(Opening::Tls, plain());
    assert_eq!(smtp.clone(), smtp);
    assert_ne!(server(Opening::Tls, plain()), smtp);
    let email = email_through(smtp);
    let answer = Response::new(400, Headers::new(), br#"{"error":"x"}"#.to_vec());
    assert!(!Reach::declines(&email, &answer));
}

fn options(table: &serde_json::Value) -> DestinationOptions {
    serde_json::from_value(table.clone()).unwrap()
}

fn reached(
    options: &DestinationOptions,
    secret: Secret<String>,
    read: Vec<Secret<String>>,
) -> herald_kinds::Reached {
    let route = RouteOptions {
        to: Addresses(vec![Mailbox::parse("team@example.org").unwrap()]),
        ..RouteOptions::default()
    };
    options
        .reach_reading(
            &Placed::new(route),
            "https://herald.example.org",
            (secret, read),
        )
        .unwrap()
}

#[test]
fn a_table_reaches_its_server_signing_in_by_login_or_by_google_s_token() {
    let login = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.example.org",
        "auth": "login", "username": "herald", "password": { "secret": "SMTP_PASSWORD" },
    }));
    assert_eq!(
        reached(&login, password(), Vec::new()).streams_to(),
        Some(dial("smtp.example.org", 465, Opening::Tls))
    );
    let google = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.gmail.com",
        "auth": "xoauth2", "oauth": "google", "client_id": "client",
        "client_secret": { "secret": "GOOGLE_CLIENT_SECRET" },
        "refresh_token": { "secret": "GOOGLE_REFRESH_TOKEN" },
    }));
    let email = reached(
        &google,
        Secret::named("GOOGLE_REFRESH_TOKEN", "refresh"),
        vec![Secret::named("GOOGLE_CLIENT_SECRET", "client-secret")],
    );
    assert_eq!(
        email.base().bases(),
        Some(vec!["https://oauth2.googleapis.com/token".to_owned()])
    );
    let streams =
        ScriptedStreams::new(&[GREETED, OFFERS, "235\r\n", OK, OK, "354\r\n", OK, "221\r\n"]);
    let http = ScriptedHttp::new(vec![token(3600)]);
    let announcement = crate::common::announced();
    let entry = herald_core::Entry::new(announcement.key);
    let sent = pollster::block_on(email.send(
        &http,
        herald_kinds::Signing {
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            streams: &streams,
        },
        &herald_core::Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap();
    assert_eq!(sent, Sent::Landed(Facts::default()));
    assert!(
        streams
            .kept()
            .contains(&"C: EHLO example.org\r\n".to_owned()),
        "{:?}",
        streams.kept()
    );
    let requests = http.requests();
    assert_eq!(
        undeclared_by(&requests, &[("transport", "smtp"), ("oauth", "google")]),
        Vec::<String>::new()
    );
    assert_eq!(
        field(&body(&requests[0]), "refresh_token").as_deref(),
        Some("refresh")
    );
    let auth = streams
        .kept()
        .into_iter()
        .find(|said| said.starts_with("C: AUTH"))
        .unwrap();
    assert_eq!(
        decoded(&auth, "C: AUTH XOAUTH2 "),
        format!(
            "user=releases@example.org\x01auth=Bearer {}\x01\x01",
            minted()
        )
        .into_bytes()
    );
    let delegated = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.gmail.com",
        "auth": "xoauth2", "oauth": "google", "username": "team@example.org",
        "service_account": "herald@project.iam.gserviceaccount.com",
        "private_key": { "secret": "GOOGLE_PRIVATE_KEY" },
    }));
    assert_eq!(
        delegated.credential().map(|secret| secret.secret.as_str()),
        Some("GOOGLE_PRIVATE_KEY")
    );
    assert!(
        reached(
            &delegated,
            Secret::named("GOOGLE_PRIVATE_KEY", "key"),
            Vec::new()
        )
        .streams_to()
        .is_some()
    );
}

#[test]
fn a_table_reaches_its_server_with_a_password_or_as_a_microsoft_app_and_other_transports_none() {
    let plain = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.example.org",
        "username": "herald", "password": { "secret": "SMTP_PASSWORD" },
    }));
    assert_eq!(
        reached(&plain, password(), Vec::new()).streams_to(),
        Some(dial("smtp.example.org", 465, Opening::Tls))
    );
    let app = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.office365.com",
        "tls": "starttls", "auth": "xoauth2", "oauth": "microsoft",
        "tenant": "contoso.onmicrosoft.com", "client_id": "app",
        "client_secret": { "secret": "SMTP_CLIENT_SECRET" },
    }));
    assert_eq!(
        reached(&app, Secret::named("SMTP_CLIENT_SECRET", "s"), Vec::new())
            .base()
            .bases(),
        Some(vec!["https://login.microsoftonline.com".to_owned()])
    );
    let unnamed = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.example.org",
        "auth": "xoauth2",
    }));
    assert_eq!(unnamed.credential(), None);
    let ses = options(
        &json!({ "transport": "ses", "from": "releases@example.org", "region": "eu-west-1" }),
    );
    assert_eq!(
        reached(
            &ses,
            Secret::named("AWS_SECRET_ACCESS_KEY", "k"),
            vec![Secret::named("AWS_ACCESS_KEY_ID", "i")]
        )
        .streams_to(),
        None
    );
}

#[test]
fn utf8_addresses_are_taken_by_smtp_and_a_service_account_on_graph_notes_nothing_of_delegation() {
    let utf8 = options(&json!({
        "transport": "smtp", "from": "releases@example.org", "host": "smtp.example.org",
        "username": "herald", "password": { "secret": "SMTP_PASSWORD" }, "utf8_addresses": true,
    }));
    let (_, faults) = EmailKind::checked(utf8, &|_| Err(String::new())).unwrap();
    assert_eq!(faults, []);
    let graph = options(&json!({
        "transport": "graph", "from": "releases@example.org", "tenant": "contoso.onmicrosoft.com",
        "client_id": "app", "client_secret": { "secret": "GRAPH_CLIENT_SECRET" },
        "service_account": "herald@project.iam.gserviceaccount.com",
    }));
    assert_eq!(graph.notes(), [format!("{GRAPH_NOTE}.")]);
}
