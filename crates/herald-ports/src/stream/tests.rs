use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};

use lunarlight_http::HttpError;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::Stream;

use super::*;

/// A dialer that makes every connection asked for, keeping what each is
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

struct Opened {
    kept: Arc<Mutex<Vec<String>>>,
    secured: bool,
}

impl Opened {
    fn keep(&self, done: String) {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(done);
    }
}

impl Dialer for Kept {
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        let opened = Opened {
            kept: Arc::clone(&self.0),
            secured: dial.opens_secured(),
        };
        let held = dial
            .addresses
            .as_ref()
            .map(|addresses| format!(" held to {addresses:?}"))
            .unwrap_or_default();
        opened.keep(format!(
            "open {} {:?}{held}",
            dial.place().expose().as_str(),
            Opening::of(&dial)
        ));
        ready(Ok(Box::new(opened) as Box<dyn DynStream>))
    }
}

impl Stream for Opened {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> + Send {
        self.keep("read".to_owned());
        ready(Ok(handed_out(&mut b"220\r\n".to_vec(), buffer)))
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.keep(format!("write {}", text.expose().as_str()));
        ready(Ok(()))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.keep("start tls".to_owned());
        self.secured = true;
        ready(Ok(()))
    }

    fn secured(&self) -> bool {
        self.secured
    }

    fn close(&mut self) -> impl Future<Output = ()> + Send {
        self.keep("close".to_owned());
        ready(())
    }
}

fn dial(host: &str, port: u16, opening: Opening) -> Dial {
    opening.dial(host, port).unwrap()
}

fn opened(
    fenced: &Fenced<'_>,
    host: &str,
    port: u16,
    opening: Opening,
) -> Result<Box<dyn DynStream>, HttpError> {
    pollster::block_on(fenced.dial(dial(host, port, opening)))
}

fn refused(at: &str) -> HttpError {
    crate::out_of_reach(&SecretText::plain(at))
}

#[test]
fn an_opening_is_a_dial_and_a_dial_says_how_it_opens() {
    let tls = dial("smtp.example.org", 465, Opening::Tls);
    assert!(tls.opens_secured() && !tls.allows_cleartext());
    let upgraded = dial("smtp.example.org", 587, Opening::StartTls);
    assert!(!upgraded.opens_secured() && !upgraded.allows_cleartext());
    let plain = dial("127.0.0.1", 25, Opening::Plain);
    assert!(!plain.opens_secured() && plain.allows_cleartext());
    for opening in [Opening::Tls, Opening::StartTls, Opening::Plain] {
        assert_eq!(Opening::of(&dial("localhost", 25, opening)), opening);
    }
    assert_eq!(
        Opening::of(&Dial::tls("localhost", 25).unwrap().cleartext_allowed()),
        Opening::Tls
    );
    assert_eq!(
        Opening::Tls.dial("smtp.example.org", 0),
        Err(NotADial::Port)
    );
    assert!(matches!(
        Opening::Plain.dial("bad host", 25),
        Err(NotADial::Host(_))
    ));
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
    let mut held = dial("SMTP.example.org", 587, Opening::StartTls);
    held.addresses = Some(vec![IpAddr::from([192, 0, 2, 1])]);
    assert!(pollster::block_on(upgraded.dial(held)).is_ok());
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
            "open 127.0.0.1:2525 Plain",
            "open smtp.example.org:587 StartTls held to [192.0.2.1]"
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
            UnansweredKind::Refused,
            &SecretText::plain("smtp.example.org:587"),
            "the connection is not secured yet, so no secret is written over it"
        ))
    );
    let mut buffer = [0; 8];
    assert_eq!(pollster::block_on(stream.read(&mut buffer)), Ok(5));
    assert_eq!(&buffer[..5], b"220\r\n");
    assert!(!stream.secured());
    pollster::block_on(stream.start_tls()).unwrap();
    assert!(stream.secured());
    pollster::block_on(stream.write(secret())).unwrap();
    pollster::block_on(stream.close());
    assert_eq!(
        kept.said(),
        [
            "open smtp.example.org:587 StartTls",
            "write EHLO example.org",
            "read",
            "start tls",
            "write AUTH PLAIN value",
            "close"
        ]
    );
    let secure = Fenced::new(&kept, Some(dial("smtp.example.org", 465, Opening::Tls)));
    let mut secured = opened(&secure, "smtp.example.org", 465, Opening::Tls).unwrap();
    pollster::block_on(secured.write(secret())).unwrap();
    let local = Fenced::new(&kept, Some(dial("localhost", 25, Opening::Plain)));
    let mut plain = opened(&local, "localhost", 25, Opening::Plain).unwrap();
    pollster::block_on(plain.write(secret())).unwrap();
}

#[test]
fn a_host_that_opens_no_connection_refuses_each_and_names_the_ways_that_need_none() {
    let refused =
        pollster::block_on(Unstreamed.dial(dial("smtp.example.org", 465, Opening::Tls))).err();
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
fn what_is_held_is_handed_out_from_its_front_as_much_as_a_buffer_takes() {
    let mut held = b"220 ready\r\n".to_vec();
    let mut buffer = [0; 4];
    assert_eq!(handed_out(&mut held, &mut buffer), 4);
    assert_eq!(&buffer, b"220 ");
    assert_eq!(held, b"ready\r\n");
    let mut rest = [0; 64];
    assert_eq!(handed_out(&mut held, &mut rest), 7);
    assert_eq!(&rest[..7], b"ready\r\n");
    assert_eq!(held, b"");
    assert_eq!(handed_out(&mut held, &mut rest), 0);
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
