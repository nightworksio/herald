use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_secret::Secret;

use super::*;

/// Streams that open every connection asked for, keeping what each is
/// asked to do.
#[derive(Debug, Default)]
struct Kept(Arc<Mutex<Vec<String>>>);

impl Kept {
    fn said(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct Opened(Arc<Mutex<Vec<String>>>);

impl Opened {
    fn keep(&self, done: String) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(done);
    }
}

impl Streams for Kept {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        let opened = Opened(Arc::clone(&self.0));
        opened.keep(format!("open {host}:{port} {opening:?}"));
        Box::pin(ready(Ok(Box::new(opened) as Box<dyn Stream>)))
    }
}

impl Stream for Opened {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        self.keep(format!("write {}", text.expose().as_str()));
        Box::pin(ready(Ok(())))
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        self.keep("read".to_owned());
        Box::pin(ready(Ok(b"220\r\n".to_vec())))
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        self.keep("start tls".to_owned());
        Box::pin(ready(Ok(())))
    }
}

fn opened(
    fenced: &Fenced<'_>,
    host: &str,
    port: u16,
    opening: Opening,
) -> Result<Box<dyn Stream>, HttpError> {
    pollster::block_on(fenced.open(host, port, opening))
}

fn refused(at: &str) -> HttpError {
    crate::out_of_reach(&SecretText::plain(at))
}

const fn dial(host: &str, port: u16, opening: Opening) -> Dial<'_> {
    Dial {
        host,
        port,
        opening,
    }
}

#[test]
fn a_fence_opens_its_own_host_and_port_alone_as_they_open_and_a_plain_one_to_a_loopback_host_alone()
{
    let kept = Kept::default();
    let fenced = Fenced::new(&kept, Some(dial("smtp.example.org", 465, Opening::Tls)));
    assert!(opened(&fenced, "SMTP.example.org", 465, Opening::Tls).is_ok());
    for (host, port) in [("smtp.example.org", 25), ("other.example.org", 465)] {
        assert_eq!(
            opened(&fenced, host, port, Opening::Tls).err(),
            Some(refused(&format!("{host}:{port}")))
        );
    }
    for opening in [Opening::Plain, Opening::StartTls] {
        assert_eq!(
            opened(&fenced, "smtp.example.org", 465, opening).err(),
            Some(refused("smtp.example.org:465"))
        );
    }
    let upgraded = Fenced::new(
        &kept,
        Some(dial("smtp.example.org", 587, Opening::StartTls)),
    );
    assert!(opened(&upgraded, "smtp.example.org", 587, Opening::StartTls).is_ok());
    assert_eq!(
        opened(&upgraded, "smtp.example.org", 587, Opening::Tls).err(),
        Some(refused("smtp.example.org:587"))
    );
    let local = Fenced::new(&kept, Some(dial("127.0.0.1", 2525, Opening::Plain)));
    assert!(opened(&local, "127.0.0.1", 2525, Opening::Plain).is_ok());
    let remote = Fenced::new(&kept, Some(dial("smtp.example.org", 25, Opening::Plain)));
    assert_eq!(
        opened(&remote, "smtp.example.org", 25, Opening::Plain).err(),
        Some(refused("smtp.example.org:25"))
    );
    let none = Fenced::new(&kept, None);
    assert_eq!(
        opened(&none, "smtp.example.org", 465, Opening::Tls).err(),
        Some(refused("smtp.example.org:465"))
    );
    assert_eq!(
        kept.said(),
        [
            "open smtp.example.org:465 Tls",
            "open smtp.example.org:587 StartTls",
            "open 127.0.0.1:2525 Plain"
        ]
    );
}

#[test]
fn a_connection_upgraded_in_place_carries_no_secret_before_its_upgrade() {
    let kept = Kept::default();
    let fenced = Fenced::new(
        &kept,
        Some(dial("smtp.example.org", 587, Opening::StartTls)),
    );
    let mut stream = opened(&fenced, "smtp.example.org", 587, Opening::StartTls).unwrap();
    let secret =
        || SecretText::plain("AUTH PLAIN ").and_secret(Secret::named("SMTP_PASSWORD", "value"));
    pollster::block_on(stream.write(SecretText::plain("EHLO example.org"))).unwrap();
    assert_eq!(
        pollster::block_on(stream.write(secret())),
        Err(HttpError::new(
            UnansweredKind::Unconnected,
            &SecretText::plain("smtp.example.org:587"),
            CLEARTEXT
        ))
    );
    assert_eq!(pollster::block_on(stream.read()), Ok(b"220\r\n".to_vec()));
    pollster::block_on(stream.start_tls()).unwrap();
    pollster::block_on(stream.write(secret())).unwrap();
    assert_eq!(
        kept.said(),
        [
            "open smtp.example.org:587 StartTls",
            "write EHLO example.org",
            "read",
            "start tls",
            "write AUTH PLAIN value"
        ]
    );
    let secure = Fenced::new(&kept, Some(dial("smtp.example.org", 465, Opening::Tls)));
    let mut secured = opened(&secure, "smtp.example.org", 465, Opening::Tls).unwrap();
    pollster::block_on(secured.write(secret())).unwrap();
}

#[test]
fn a_host_that_opens_no_connection_refuses_each_and_names_the_ways_that_need_none() {
    let refused = pollster::block_on(Unstreamed.open("smtp.example.org", 465, Opening::Tls)).err();
    assert_eq!(
        refused,
        Some(HttpError::new(
            UnansweredKind::Unconnected,
            &SecretText::plain("smtp.example.org:465"),
            UNSTREAMED
        ))
    );
    assert!(UNSTREAMED.contains("ses, mailgun, gmail, graph, postmark or resend"));
}

#[test]
fn a_loopback_host_is_localhost_or_a_loopback_address() {
    for host in [
        "localhost",
        "LOCALHOST",
        "127.0.0.1",
        "127.8.9.10",
        "::1",
        "[::1]",
    ] {
        assert!(loopback(host), "{host}");
    }
    for host in [
        "localhost.example.org",
        "10.0.0.1",
        "::2",
        "smtp.example.org",
        "",
    ] {
        assert!(!loopback(host), "{host}");
    }
}
