//! An SMTP session's waits: a silent server left at the wait for its reply,
//! and a host with no timer, which opens no SMTP connection.

use std::time::Duration;

use herald_core::{Delivery, Entry, Sent, Step};
use herald_dest_email::{Email, UNTIMED};
use herald_kinds::{Probe, Probing, Reach, Recorded, Signing};
use herald_ports::{Opening, Unread};
use herald_testing::{FakeClock, FakeSigner, FakeTimer, ScriptedHttp, ScriptedStreams};
use lunarlight_clock::DynTimer;
use lunarlight_http::UnansweredKind;

use crate::common::{announced, email_through, now};
use crate::smtp::{GREETED, OFFERS, plain, server};

fn sent(
    email: &Email,
    streams: &ScriptedStreams,
    timer: Option<&dyn DynTimer>,
) -> Result<Sent, Unread> {
    let announcement = announced();
    let entry = Entry::new(announcement.key);
    pollster::block_on(Reach::send(
        email,
        &ScriptedHttp::new(Vec::new()),
        Signing {
            signer: &FakeSigner,
            now: now(),
            clock: &FakeClock::at(now()),
            timer,
            streams,
        },
        &Step::Post,
        &announcement,
        &Delivery::default(),
        &entry,
    ))
}

#[test]
fn a_silent_server_is_left_at_the_wait_for_its_reply() {
    let email = email_through(server(Opening::Tls, plain()));
    let streams = ScriptedStreams::silent(&[GREETED, OFFERS]);
    let timer = FakeTimer::default();
    let Err(Unread::Unanswered(error)) = sent(&email, &streams, Some(&timer)) else {
        panic!("a silent server is answered");
    };
    assert_eq!(error.unanswered(), UnansweredKind::TimedOut);
    assert!(
        error.to_string().contains("nothing came within 300s"),
        "{error}"
    );
    assert_eq!(timer.waited(), [Duration::from_mins(5)]);
    assert_eq!(streams.kept().last().map(String::as_str), Some("closed"));
}

#[test]
fn a_host_with_no_timer_opens_no_smtp_connection() {
    let email = email_through(server(Opening::Tls, plain()));
    let streams = ScriptedStreams::new(&[GREETED, OFFERS]);
    let Err(Unread::Unanswered(error)) = sent(&email, &streams, None) else {
        panic!("a host with no timer sends by SMTP");
    };
    assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
    assert!(error.to_string().contains(UNTIMED), "{error}");
    let probes = pollster::block_on(email.probe(
        &ScriptedHttp::new(Vec::new()),
        &Delivery::default(),
        Probing {
            recorded: Recorded::Kept,
            now: now(),
            clock: &FakeClock::at(now()),
            timer: None,
            signer: &FakeSigner,
            streams: &streams,
        },
    ));
    let [Probe::Credential(why)] = probes.as_slice() else {
        panic!("{probes:?}");
    };
    assert!(why.contains(UNTIMED), "{why}");
    assert_eq!(streams.kept(), Vec::<String>::new());
}
