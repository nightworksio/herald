use herald_core::{Delivery, Entry, Facts, Sent, Step, Waits};
use herald_dest_email::{
    EXCHANGE, Email, INJECTED, Login, Oauth, Registered, STRIPPED, Smtp, port,
};
use herald_kinds::{Probe, Probing, Reach, Recorded, Signing};
use herald_oauth::microsoft::Cloud;
use herald_ports::{Opening, Unread};
use herald_testing::{FakeSigner, ScriptedHttp, ScriptedStreams};
use lunarlight_crypto::decode_base64;
use lunarlight_http::{Headers, HttpError, Response, UnansweredKind};
use lunarlight_mail::{
    Kind, MOST_REPLY as REPLY_MOST, MOST_REPLY_LINE as LINE_MOST, MOST_REPLY_LINES as REPLY_LINES,
    Mechanism, Replies, stuffed,
};
use lunarlight_secret::{Secret, SecretText};

use crate::common::{announced, body, dial, email_through, field, minted, now, token};

pub(crate) const GREETED: &str = "220 smtp.example.org ESMTP\r\n";
pub(crate) const OFFERS: &str =
    "250-smtp.example.org\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n";
pub(crate) const OK: &str = "250 2.0.0 ok\r\n";
pub(crate) const UNREADABLE: &str = "the SMTP server answered with something that is no SMTP reply";

pub(crate) fn password() -> Secret<String> {
    Secret::named("SMTP_PASSWORD", "value")
}

pub(crate) fn plain() -> Login {
    Login::Password {
        mechanism: Mechanism::Plain,
        username: "herald".to_owned(),
        password: password(),
    }
}

pub(crate) fn server(opening: Opening, login: Login) -> Smtp {
    Smtp::new(
        "smtp.example.org",
        port(opening),
        opening,
        "example.org",
        login,
    )
}

/// Why `replies` holds no reply, by its kind.
fn garbled(read: Result<Option<lunarlight_mail::Reply>, lunarlight_mail::Error>) -> Option<Kind> {
    read.err().map(|error| error.reason())
}

pub(crate) fn sent_through(email: &Email, streams: &ScriptedStreams, http: &ScriptedHttp) -> Sent {
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    pollster::block_on(Reach::send(
        email,
        http,
        Signing {
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            streams,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap()
}

pub(crate) fn session(smtp: Smtp, replies: &[&str]) -> (Sent, Vec<String>) {
    let streams = ScriptedStreams::new(replies);
    let sent = sent_through(
        &email_through(smtp),
        &streams,
        &ScriptedHttp::new(Vec::new()),
    );
    (sent, streams.kept())
}

pub(crate) fn decoded(line: &str, prefix: &str) -> Vec<u8> {
    let encoded = line.strip_prefix(prefix).unwrap().trim_end();
    decode_base64(encoded).unwrap()
}

/// What herald said, the message's own lines left out.
fn commands(kept: &[String]) -> Vec<&str> {
    kept.iter()
        .map(String::as_str)
        .filter(|said| !said.starts_with("C: Date:"))
        .collect()
}

#[test]
fn a_message_goes_over_tls_from_the_first_byte_signed_in_with_its_password_to_every_recipient() {
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "235 2.7.0\r\n",
            OK,
            OK,
            OK,
            OK,
            OK,
            "354 go\r\n",
            OK,
            "221 bye\r\n",
        ],
    );
    assert_eq!(sent, Sent::Landed(Facts::default()));
    let commands = commands(&kept);
    assert_eq!(
        commands[..2],
        ["open smtp.example.org:465 Tls", "C: EHLO example.org\r\n"]
    );
    assert_eq!(
        decoded(commands[2], "C: AUTH PLAIN "),
        [b"\0herald\0".as_slice(), password().expose().as_bytes()].concat()
    );
    assert_eq!(
        commands[3..],
        [
            "C: MAIL FROM:<releases@example.org>\r\n",
            "C: RCPT TO:<team@example.org>\r\n",
            "C: RCPT TO:<ops@example.org>\r\n",
            "C: RCPT TO:<lead@example.org>\r\n",
            "C: RCPT TO:<hidden@example.org>\r\n",
            "C: DATA\r\n",
            "C: QUIT\r\n",
            "closed"
        ]
    );
    let message = kept
        .iter()
        .find(|said| said.starts_with("C: Date:"))
        .unwrap();
    assert!(message.ends_with("\r\n.\r\n"), "{message}");
    assert!(!message.contains("hidden@example.org"), "{message}");
    assert!(
        message.contains(
            "\r\nTo: \"Team\" <team@example.org>, <ops@example.org>\r\nCc: <lead@example.org>\r\n"
        ),
        "{message}"
    );
}

#[test]
fn starttls_is_required_where_named_and_herald_greets_again_after_it() {
    let upgraded = "250-smtp.example.org\r\n250-STARTTLS\r\n250 AUTH PLAIN\r\n";
    let (sent, kept) = session(
        server(Opening::StartTls, plain()),
        &[
            GREETED,
            upgraded,
            "220 2.0.0 go\r\n",
            OFFERS,
            "235 2.7.0\r\n",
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
    assert_eq!(
        kept[..5],
        [
            "open smtp.example.org:587 StartTls",
            "C: EHLO example.org\r\n",
            "C: STARTTLS\r\n",
            "TLS",
            "C: EHLO example.org\r\n"
        ]
    );
    assert!(kept[5].starts_with("C: AUTH PLAIN "), "{}", kept[5]);
    let stripped = "250-smtp.example.org\r\n250 AUTH PLAIN LOGIN\r\n";
    let (sent, kept) = session(
        server(Opening::StartTls, plain()),
        &[GREETED, stripped, "221\r\n"],
    );
    assert_eq!(sent, Sent::Refused(STRIPPED.to_owned()));
    assert_eq!(
        kept,
        [
            "open smtp.example.org:587 StartTls",
            "C: EHLO example.org\r\n",
            "C: QUIT\r\n",
            "closed"
        ]
    );
}

#[test]
fn login_sends_its_user_name_and_password_each_when_asked() {
    let login = Login::Password {
        mechanism: Mechanism::Login,
        username: "herald".to_owned(),
        password: password(),
    };
    let (sent, kept) = session(
        server(Opening::Tls, login),
        &[
            GREETED,
            OFFERS,
            "334 VXNlcm5hbWU6\r\n",
            "334 UGFzc3dvcmQ6\r\n",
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
    assert_eq!(kept[2], "C: AUTH LOGIN\r\n");
    assert_eq!(decoded(&kept[3], "C: "), b"herald");
    assert_eq!(decoded(&kept[4], "C: "), password().expose().as_bytes());
}

#[test]
fn a_refused_sign_in_is_named_by_its_codes_alone_and_nothing_is_sent() {
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "535 5.7.8 bad credentials for herald\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        Sent::Refused("the SMTP server refused herald's sign-in, answering 535 5.7.8".to_owned())
    );
    assert_eq!(kept[kept.len() - 2..], ["C: QUIT\r\n", "closed"]);
    assert!(!kept.iter().any(|said| said.starts_with("C: MAIL")));
    let unoffered = "250-smtp.example.org\r\n250 AUTH CRAM-MD5\r\n";
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[GREETED, unoffered, "221\r\n"],
    );
    assert_eq!(
        sent,
        Sent::Refused(
            "the SMTP server does not offer AUTH PLAIN; set auth to a mechanism it offers"
                .to_owned()
        )
    );
}

#[test]
fn a_recipient_refused_stops_the_message_naming_its_place_and_a_transient_one_waits() {
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "235\r\n",
            OK,
            OK,
            "550 5.1.1 no such user ops@example.org\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        Sent::Refused(
            "the SMTP server refused to[1], so herald sent the message to no one, answering 550 5.1.1"
                .to_owned()
        )
    );
    assert!(!kept.iter().any(|said| said == "C: DATA\r\n"));
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[
            GREETED,
            OFFERS,
            "235\r\n",
            OK,
            "451 4.7.1 later\r\n",
            "221\r\n",
        ],
    );
    assert_eq!(sent, Sent::RetryAfter(Waits::DEFAULT.outage));
}

#[test]
fn a_server_bounding_messages_or_lacking_smtputf8_is_refused_before_mail_from() {
    let small = "250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SIZE 100\r\n";
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, small, "235\r\n", "221\r\n"],
    );
    let Sent::Refused(why) = sent else {
        panic!("a message over SIZE is sent: {sent:?}")
    };
    assert!(
        why.starts_with("the SMTP server takes messages of at most 100 bytes, and this one is "),
        "{why}"
    );
    assert!(!kept.iter().any(|said| said.starts_with("C: MAIL")));
    let sized = "250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SIZE 1000000\r\n";
    let (_, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, sized, "235\r\n", "500\r\n", "221\r\n"],
    );
    let mail = kept
        .iter()
        .find(|said| said.starts_with("C: MAIL"))
        .unwrap();
    assert!(
        mail.starts_with("C: MAIL FROM:<releases@example.org> SIZE="),
        "{mail}"
    );
}

#[test]
fn an_answer_that_is_no_smtp_reply_or_a_closed_connection_sends_nothing_more() {
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &["HTTP/1.1 400 Bad Request\r\n"],
    );
    assert_eq!(sent, Sent::Refused(UNREADABLE.to_owned()));
    let streams = ScriptedStreams::new(&[GREETED]);
    let email = email_through(server(Opening::Tls, plain()));
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    let closed = pollster::block_on(Reach::send(
        &email,
        &ScriptedHttp::new(Vec::new()),
        Signing {
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            streams: &streams,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ));
    assert!(
        matches!(&closed, Err(Unread::Unanswered(error)) if error.unanswered() == UnansweredKind::Broken),
        "{closed:?}"
    );
}

#[test]
fn replies_are_read_whole_across_reads_and_bounded() {
    let mut replies = Replies::default();
    replies.take(b"250-first\r\n250-SIZE 10");
    assert!(matches!(replies.reply(), Ok(None)));
    replies.take(b"\r\n250 last\r\n354 go\r\n");
    let reply = replies.reply().unwrap().unwrap();
    assert_eq!((reply.code(), reply.lines().len()), (250, 3));
    assert_eq!(replies.reply().unwrap().unwrap().code(), 354);
    replies.take(b"250-one\r\n251 two\r\n");
    assert_eq!(garbled(replies.reply()), Some(Kind::UnreadableReply));
    let mut long = Replies::default();
    long.take(&vec![b'2'; 4_096]);
    assert_eq!(garbled(long.reply()), Some(Kind::ReplyTooLong));
    let mut named = Replies::default();
    named.take(b"535 5.7.8 Error: authentication failed: secret\r\n");
    assert_eq!(named.reply().unwrap().unwrap().named(), "535 5.7.8");
    named.take(b"550 no enhanced code\r\n");
    assert_eq!(named.reply().unwrap().unwrap().named(), "550");
}

#[test]
fn a_line_starting_with_a_dot_is_written_with_one_more_and_the_message_ends_in_a_dot() {
    assert_eq!(
        stuffed("a\r\n.b\r\n..c\r\n").expect("stuffed"),
        "a\r\n..b\r\n...c\r\n.\r\n"
    );
    assert_eq!(stuffed("a").expect("stuffed"), "a\r\n.\r\n");
}

pub(crate) fn microsoft(cloud: Cloud, resource: &str) -> Smtp {
    Smtp::new(
        "smtp.office365.com",
        587,
        Opening::StartTls,
        "example.org",
        Login::Oauth {
            username: "releases@example.org".to_owned(),
            oauth: Oauth::Microsoft {
                app: Registered {
                    cloud,
                    tenant: "contoso.onmicrosoft.com".to_owned(),
                    client_id: "app".to_owned(),
                    client_secret: Secret::named("SMTP_CLIENT_SECRET", ["s", "3"].concat()),
                },
                resource: resource.to_owned(),
            },
        },
    )
}

#[test]
fn xoauth2_signs_in_with_a_token_for_exchange_online_held_and_sent_in_its_sasl_string() {
    let starttls = "250-smtp.office365.com\r\n250 STARTTLS\r\n";
    let streams = ScriptedStreams::new(&[
        GREETED,
        starttls,
        "220 go\r\n",
        OFFERS,
        "235 2.7.0\r\n",
        OK,
        OK,
        OK,
        OK,
        OK,
        "354\r\n",
        OK,
        "221\r\n",
    ]);
    let http = ScriptedHttp::new(vec![token(3600)]);
    let email = email_through(microsoft(Cloud::Public, EXCHANGE));
    assert_eq!(
        sent_through(&email, &streams, &http),
        Sent::Landed(Facts::default())
    );
    let requests = http.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url.redacted(),
        "https://login.microsoftonline.com/contoso.onmicrosoft.com/oauth2/v2.0/token"
    );
    assert_eq!(
        field(&body(&requests[0]), "scope").as_deref(),
        Some("https://outlook.office365.com/.default")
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
    assert_eq!(
        email.base().bases(),
        Some(vec!["https://login.microsoftonline.com".to_owned()])
    );
}

#[test]
fn a_sign_in_that_gives_no_token_opens_no_connection() {
    let streams = ScriptedStreams::new(&[]);
    let refused = Response::new(
        401,
        Headers::new(),
        br#"{"error":"invalid_client"}"#.to_vec(),
    );
    let http = ScriptedHttp::new(vec![refused]);
    let email = email_through(microsoft(Cloud::Public, EXCHANGE));
    let Sent::Refused(why) = sent_through(&email, &streams, &http) else {
        panic!("a send without a token lands")
    };
    assert!(why.contains("Microsoft's sign-in service"), "{why}");
    assert_eq!(streams.kept(), [] as [String; 0]);
}

#[test]
fn a_tenant_that_is_no_path_segment_asks_for_no_token_and_opens_no_connection() {
    let smtp = Smtp::new(
        "smtp.office365.com",
        587,
        Opening::StartTls,
        "example.org",
        Login::Oauth {
            username: "releases@example.org".to_owned(),
            oauth: Oauth::Microsoft {
                app: Registered {
                    cloud: Cloud::Public,
                    tenant: "..".to_owned(),
                    client_id: "app".to_owned(),
                    client_secret: Secret::named("SMTP_CLIENT_SECRET", ["s", "3"].concat()),
                },
                resource: EXCHANGE.to_owned(),
            },
        },
    );
    let streams = ScriptedStreams::new(&[]);
    let http = ScriptedHttp::new(Vec::new());
    let sent = sent_through(&email_through(smtp), &streams, &http);
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("app's tenant")),
        "{sent:?}"
    );
    assert_eq!(http.requests().len(), 0);
    assert_eq!(streams.kept(), [] as [String; 0]);
}

#[test]
fn a_probe_signs_in_and_quits_before_mail_from() {
    let streams = ScriptedStreams::new(&[GREETED, OFFERS, "235 2.7.0\r\n", "221\r\n"]);
    let email = email_through(server(Opening::Tls, plain()));
    let probes = pollster::block_on(email.probe(
        &ScriptedHttp::new(Vec::new()),
        &Delivery::default(),
        Probing {
            recorded: Recorded::Kept,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            signer: &FakeSigner,
            streams: &streams,
        },
    ));
    assert_eq!(probes, [Probe::Taken]);
    let kept = streams.kept();
    assert_eq!(kept[kept.len() - 2..], ["C: QUIT\r\n", "closed"]);
    assert!(!kept.iter().any(|said| said.starts_with("C: MAIL")));
    let unreached = ScriptedStreams::refusing(HttpError::new(
        UnansweredKind::Unconnected,
        &SecretText::plain("smtp.example.org:465"),
        "no route",
    ));
    let probes = pollster::block_on(email.probe(
        &ScriptedHttp::new(Vec::new()),
        &Delivery::default(),
        Probing {
            recorded: Recorded::Kept,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            signer: &FakeSigner,
            streams: &unreached,
        },
    ));
    assert_eq!(
        probes,
        [Probe::Credential(
            "the SMTP server could not be reached: smtp.example.org:465 could not be reached: no route"
                .to_owned()
        )]
    );
}

#[test]
fn a_destination_by_smtp_connects_to_its_own_host_and_port_and_reaches_no_url_with_a_password() {
    let email = email_through(server(Opening::Tls, plain()));
    assert_eq!(
        Reach::streams_to(&email),
        Some(dial("smtp.example.org", 465, Opening::Tls))
    );
    assert_eq!(email.base().bases(), Some(Vec::new()));
    assert_eq!(
        (
            port(Opening::Tls),
            port(Opening::StartTls),
            port(Opening::Plain)
        ),
        (465, 587, 25)
    );
}

#[test]
fn a_host_no_connection_is_made_to_is_dialled_by_no_destination_and_unreached_at_each_send() {
    let smtp = Smtp::new("mail.123", 465, Opening::Tls, "example.org", plain());
    let email = email_through(smtp);
    assert_eq!(Reach::streams_to(&email), None);
    let streams = ScriptedStreams::new(&[]);
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    let unreached = pollster::block_on(Reach::send(
        &email,
        &ScriptedHttp::new(Vec::new()),
        Signing {
            signer: &FakeSigner,
            now: now(),
            clock: &herald_testing::FakeClock::at(now()),
            timer: Some(&herald_testing::FakeTimer::default()),
            streams: &streams,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ));
    let why = Opening::Tls.dial("mail.123", 465).unwrap_err();
    assert_eq!(
        unreached,
        Err(Unread::Unanswered(HttpError::new(
            UnansweredKind::Unconnected,
            &SecretText::plain("mail.123:465"),
            why
        )))
    );
    assert_eq!(streams.kept(), [] as [String; 0]);
}

#[test]
fn a_server_asking_again_after_the_password_is_refused_rather_than_answered_forever() {
    let login = Login::Password {
        mechanism: Mechanism::Login,
        username: "herald".to_owned(),
        password: password(),
    };
    let (sent, kept) = session(
        server(Opening::Tls, login),
        &[
            GREETED, OFFERS, "334 \r\n", "334 \r\n", "334 \r\n", "221\r\n",
        ],
    );
    assert_eq!(
        sent,
        Sent::Refused("the SMTP server refused herald's sign-in, answering 334".to_owned())
    );
    assert_eq!(kept.len(), 7, "{kept:?}");
}

#[test]
fn bytes_after_the_answer_to_starttls_before_tls_began_end_the_session_unsecured_and_unsigned() {
    let starttls = "250-smtp.example.org\r\n250-STARTTLS\r\n250 AUTH PLAIN\r\n";
    let (sent, kept) = session(
        server(Opening::StartTls, plain()),
        &[GREETED, starttls, "220 ready\r\n250 injected\r\n", OFFERS],
    );
    assert_eq!(sent, Sent::Refused(INJECTED.to_owned()));
    assert_eq!(
        kept,
        [
            "open smtp.example.org:587 StartTls",
            "C: EHLO example.org\r\n",
            "C: STARTTLS\r\n",
            "closed"
        ]
    );
}

#[test]
fn a_reply_is_bounded_by_its_lines_and_by_every_byte_of_them() {
    let mut many = Replies::default();
    many.take("250-\r\n".repeat(REPLY_LINES).as_bytes());
    assert!(matches!(many.reply(), Ok(None)));
    many.take(b"250-\r\n");
    assert_eq!(garbled(many.reply()), Some(Kind::ReplyTooLong));
    let text = "x".repeat(125);
    let lines = REPLY_MOST / (text.len() + 6) + 1;
    assert!(lines <= REPLY_LINES && lines * text.len() <= REPLY_MOST);
    let mut long = Replies::default();
    long.take(format!("250-{text}\r\n").repeat(lines).as_bytes());
    assert_eq!(garbled(long.reply()), Some(Kind::ReplyTooLong));
    let mut whole = Replies::default();
    whole.take(format!("250-{text}\r\n").repeat(lines - 2).as_bytes());
    whole.take(b"250 last\r\n");
    assert_eq!(
        whole
            .reply()
            .map(|reply| reply.map(|reply| reply.lines().len()))
            .ok(),
        Some(Some(lines - 1))
    );
    assert!(!whole.pending());
}

/// The one reply `bytes` hold, or why they are none.
fn read_whole(bytes: &[u8]) -> Result<Option<usize>, Kind> {
    let mut replies = Replies::default();
    replies.take(bytes);
    replies
        .reply()
        .map(|reply| reply.map(|reply| reply.lines().len()))
        .map_err(|error| error.reason())
}

#[test]
fn a_reply_at_each_bound_is_read_and_one_byte_past_it_is_not() {
    let line = |code: &str, length: usize| format!("{code}{}\r\n", "x".repeat(length - 4));
    assert_eq!(read_whole(line("250 ", LINE_MOST).as_bytes()), Ok(Some(1)));
    assert_eq!(
        read_whole(line("250 ", LINE_MOST + 1).as_bytes()),
        Err(Kind::ReplyTooLong)
    );
    assert_eq!(read_whole(&vec![b'2'; LINE_MOST]), Ok(None));
    assert_eq!(
        read_whole(&vec![b'2'; LINE_MOST + 1]),
        Err(Kind::ReplyTooLong)
    );
    let lines = REPLY_MOST / LINE_MOST;
    let most = format!(
        "{}{}",
        line("250-", LINE_MOST - 2).repeat(lines - 1),
        line("250 ", LINE_MOST - 2)
    );
    assert_eq!(most.len(), REPLY_MOST);
    assert_eq!(read_whole(most.as_bytes()), Ok(Some(lines)));
    let over = format!(
        "{}{}",
        line("250-", LINE_MOST - 2).repeat(lines - 1),
        line("250 ", LINE_MOST - 1)
    );
    assert_eq!(read_whole(over.as_bytes()), Err(Kind::ReplyTooLong));
    let counted = format!("{}250 \r\n", "250-\r\n".repeat(REPLY_LINES - 1));
    assert_eq!(read_whole(counted.as_bytes()), Ok(Some(REPLY_LINES)));
    let more = format!("{}250 \r\n", "250-\r\n".repeat(REPLY_LINES));
    assert_eq!(read_whole(more.as_bytes()), Err(Kind::ReplyTooLong));
}

#[test]
fn an_enhanced_status_code_is_a_class_of_2_4_or_5_and_two_parts_of_one_to_three_digits() {
    let named = |line: &str| {
        let mut replies = Replies::default();
        replies.take(line.as_bytes());
        replies.reply().unwrap().unwrap().named()
    };
    for (line, name) in [
        ("550 5.7.8 refused\r\n", "550 5.7.8"),
        ("250 2.0.0\r\n", "250 2.0.0"),
        ("450 4.123.999 later\r\n", "450 4.123.999"),
        ("550 3.7.8 refused\r\n", "550"),
        ("550 5.7 refused\r\n", "550"),
        ("550 5.7.8.9 refused\r\n", "550"),
        ("550 5.1234.1 refused\r\n", "550"),
        ("550 5.7.1234 refused\r\n", "550"),
        ("550 5.x.1 refused\r\n", "550"),
        ("550 5..1 refused\r\n", "550"),
    ] {
        assert_eq!(named(line), name, "{line}");
    }
}

/// The length of the message a session sends, as a server bounding
/// messages to 100 bytes is told it.
fn message_length() -> usize {
    let small = "250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SIZE 100\r\n";
    let (sent, _) = session(
        server(Opening::Tls, plain()),
        &[GREETED, small, "235\r\n", "221\r\n"],
    );
    let Sent::Refused(why) = sent else {
        panic!("a message over SIZE is sent: {sent:?}")
    };
    why.split("this one is ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .and_then(|length| length.parse().ok())
        .unwrap()
}

#[test]
fn a_message_exactly_the_size_the_server_takes_is_sent_and_size_0_bounds_nothing() {
    let length = message_length();
    let sized =
        |most: usize| format!("250-smtp.example.org\r\n250-AUTH PLAIN\r\n250 SIZE {most}\r\n");
    let (_, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, &sized(length), "235\r\n", "500\r\n", "221\r\n"],
    );
    assert!(
        kept.contains(&format!(
            "C: MAIL FROM:<releases@example.org> SIZE={length}\r\n"
        )),
        "{kept:?}"
    );
    let (sent, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, &sized(length - 1), "235\r\n", "221\r\n"],
    );
    assert!(matches!(sent, Sent::Refused(_)), "{sent:?}");
    assert!(!kept.iter().any(|said| said.starts_with("C: MAIL")));
    let (_, kept) = session(
        server(Opening::Tls, plain()),
        &[GREETED, &sized(0), "235\r\n", "500\r\n", "221\r\n"],
    );
    assert!(
        kept.contains(&"C: MAIL FROM:<releases@example.org>\r\n".to_owned()),
        "{kept:?}"
    );
}
