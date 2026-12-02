//! What the tests of the transports that sign in share: a time, an
//! announcement of two parts, a send and a probe through a scripted `Http`,
//! and the answers it scripts.

use herald_core::{Announcement, Delivery, Entry, Sent, Step, Text};
use herald_dest_email::{Addressing, Carrier, Email, EmailKind, Mailbox, Recipients};
use herald_kinds::{
    DestinationKind, Permit, Probe, Probing, Reach, Recorded, Setting, Signing, declares,
};
use herald_ports::{Dial, Opening, Request, Response};
use herald_testing::{FakeSigner, ScriptedHttp, path_of, sample, undeclared};
use jiff::Timestamp;
use serde_json::Value;

pub const NOW: &str = "2026-11-28T12:00:00Z";

pub fn now() -> Timestamp {
    NOW.parse().unwrap()
}

pub fn mailbox(text: &str) -> Mailbox {
    Mailbox::parse(text).unwrap()
}

/// One recipient in each of `to`, `cc` and `bcc`, the first two in `to`.
pub fn recipients() -> Recipients {
    Recipients::new(
        vec![
            mailbox("Team <team@example.org>"),
            mailbox("ops@example.org"),
        ],
        vec![mailbox("lead@example.org")],
        vec![mailbox("hidden@example.org")],
    )
    .unwrap()
}

pub fn addressed(recipients: Recipients) -> Addressing {
    Addressing {
        from: mailbox("herald <releases@example.org>"),
        reply_to: None,
        recipients,
        most: 262_144,
    }
}

pub fn email_through(carrier: impl Into<Carrier>) -> Email {
    Email::new(addressed(recipients()), carrier)
}

/// The recipients of [`recipients`] but its blind copy.
pub fn named() -> Recipients {
    Recipients::new(
        vec![
            mailbox("Team <team@example.org>"),
            mailbox("ops@example.org"),
        ],
        vec![mailbox("lead@example.org")],
        Vec::new(),
    )
    .unwrap()
}

/// An email to [`named`] through `carrier`, as a transport reading its
/// recipients from its fields alone is sent one where no `blind_copies`
/// is set.
pub fn email_named(carrier: impl Into<Carrier>) -> Email {
    Email::new(addressed(named()), carrier)
}

pub fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> Response {
    Response {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: body.as_bytes().to_vec(),
    }
}

pub fn json(status: u16, body: &Value) -> Response {
    answer(
        status,
        &[("Content-Type", "application/json")],
        &body.to_string(),
    )
}

/// A token answer, the token built at run time.
pub fn token(seconds: i64) -> Response {
    json(
        200,
        &serde_json::json!({ "access_token": minted(), "expires_in": seconds }),
    )
}

pub fn minted() -> String {
    ["acc", "ess"].concat()
}

pub fn announced() -> Announcement {
    let mut announcement = sample::announcement();
    announcement.link = None;
    announcement.parts = vec![
        Text {
            body: "Added the gate".to_owned(),
            html: None,
        },
        Text {
            body: "more".to_owned(),
            html: None,
        },
    ];
    announcement
}

pub fn sent(email: &Email, http: &ScriptedHttp, step: &Step) -> Sent {
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    pollster::block_on(Reach::send(
        email,
        http,
        Signing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            now: now(),
        },
        step,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
    .unwrap()
}

pub fn probed(email: &Email, answers: Vec<Response>) -> (Vec<Probe>, Vec<Request>) {
    let http = ScriptedHttp::new(answers);
    let probes = pollster::block_on(email.probe(
        &http,
        &Delivery::default(),
        Probing {
            streams: &herald_ports::Unstreamed,
            signer: &FakeSigner,
            recorded: Recorded::Kept,
            now: now(),
        },
    ));
    (probes, http.requests())
}

/// Each of `requests` that no permit of the email kind declares, of those
/// whose condition holds where the config's keys are `keys`.
pub fn undeclared_by(requests: &[Request], keys: &[(&str, &str)]) -> Vec<String> {
    let read = |key: &str| {
        keys.iter()
            .find(|(named, _)| *named == key)
            .map(|(_, value)| Setting::Text((*value).to_owned()))
    };
    let permits: Vec<Permit> = EmailKind::PERMITS
        .iter()
        .filter(|permit| permit.when.holds(&read))
        .copied()
        .collect();
    let called: Vec<(&str, String)> = requests
        .iter()
        .map(|request| (request.method.as_str(), path_of(&request.url.redacted())))
        .collect();
    undeclared(&called, |method, path| declares(&permits, method, path))
}

pub fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.redacted())
}

pub fn body(request: &Request) -> String {
    String::from_utf8(request.body.clone()).unwrap()
}

/// The value of the form field `name` in `form`, decoded.
pub fn field(form: &str, name: &str) -> Option<String> {
    form.split('&').find_map(|pair| {
        let (named, value) = pair.split_once('=')?;
        (named == name).then(|| {
            herald_core::Escaping::UNRESERVED
                .unescape(value)
                .unwrap_or_default()
        })
    })
}

pub(crate) const fn dial(host: &str, port: u16, opening: Opening) -> Dial<'_> {
    Dial {
        host,
        port,
        opening,
    }
}
