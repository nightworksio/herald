//! The sessions a route that sends over a connection of its own would
//! hold, kept line by line and sent nowhere (ADR-0094, ADR-0095).

use std::future::{Future, pending, ready};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use herald_ports::{Opening, handed_out};
use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};

/// One session a step would hold: the host and port it connects to, how
/// it is secured as it opens, and each line herald would write, its
/// secrets by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    /// The host and port, as `host:port`.
    pub to: String,
    /// How it is secured as it opens.
    pub opening: Opening,
    /// Each line herald would write, in order, its secrets by name; the
    /// upgrade to TLS in place shown as [`UPGRADED`].
    pub lines: Vec<String>,
}

/// How a conversation shows its upgrade to TLS in place.
pub const UPGRADED: &str = "(the connection is upgraded to TLS here)";

/// The time of a session [`Talking`] holds: the instant it is told,
/// through the whole session, as every answer comes at once.
#[derive(Debug)]
pub(crate) struct Stopped(pub(crate) Timestamp);

impl Clock for Stopped {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// The waits of a session [`Talking`] holds: none ever passes, as every
/// answer comes at once.
#[derive(Debug)]
pub(crate) struct Unwaited;

impl Timer for Unwaited {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        pending()
    }
}

/// A `Dialer` that connects nowhere: each connection answers as a server
/// that offers everything herald asks for and takes all it is sent, and
/// keeps each line herald writes.
#[derive(Debug, Clone, Default)]
pub struct Talking {
    kept: Arc<Mutex<Vec<Conversation>>>,
}

impl Talking {
    /// Each conversation held since this was last asked, in order.
    #[must_use]
    pub fn taken(&self) -> Vec<Conversation> {
        std::mem::take(&mut *self.kept.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn noted(&self, line: String) {
        if let Some(conversation) = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last_mut()
        {
            conversation.lines.push(line);
        }
    }
}

impl Dialer for Talking {
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Conversation {
                to: format!("{}:{}", dial.host(), dial.port()),
                opening: Opening::of(&dial),
                lines: Vec::new(),
            });
        ready(Ok(Box::new(Talked {
            talking: self.clone(),
            answer: GREETING.as_bytes().to_vec(),
            prompts: 0,
            secured: dial.opens_secured(),
        }) as Box<dyn DynStream>))
    }
}

/// What the server greets herald with.
const GREETING: &str = "220 preview\r\n";

/// What the server answers `EHLO` with: everything herald asks for.
const OFFERED: &str =
    "250-preview\r\n250-STARTTLS\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 SMTPUTF8\r\n";

/// One connection [`Talking`] made.
struct Talked {
    talking: Talking,
    answer: Vec<u8>,
    prompts: u8,
    secured: bool,
}

impl Talked {
    /// What the server answers `line` with.
    fn answering(&mut self, line: &str) -> &'static str {
        if self.prompts > 0 {
            self.prompts -= 1;
            return if self.prompts > 0 {
                "334 \r\n"
            } else {
                "235 2.7.0\r\n"
            };
        }
        let command = line.split(' ').next().unwrap_or_default().trim_end();
        match command.to_ascii_uppercase().as_str() {
            "EHLO" => OFFERED,
            "STARTTLS" => "220 2.0.0\r\n",
            "AUTH" if line.trim_end().eq_ignore_ascii_case("AUTH LOGIN") => {
                self.prompts = 2;
                "334 \r\n"
            }
            "AUTH" => "235 2.7.0\r\n",
            "DATA" => "354 \r\n",
            _ => "250 2.0.0\r\n",
        }
    }
}

impl Stream for Talked {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> + Send {
        ready(Ok(handed_out(&mut self.answer, buffer)))
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        let shown = text.redacted();
        let first = text.expose();
        self.answer = self
            .answering(first.lines().next().unwrap_or_default())
            .as_bytes()
            .to_vec();
        for line in shown.trim_end_matches("\r\n").split("\r\n") {
            self.talking.noted(line.to_owned());
        }
        ready(Ok(()))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.talking.noted(UPGRADED.to_owned());
        self.secured = true;
        ready(Ok(()))
    }

    fn secured(&self) -> bool {
        self.secured
    }

    fn close(&mut self) -> impl Future<Output = ()> + Send {
        ready(())
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Waker};

    use super::*;

    #[test]
    fn a_session_s_clock_stays_where_it_is_told_and_no_wait_of_it_passes() {
        let at = Timestamp::from_second(1_700_000_000).unwrap();
        assert_eq!(Stopped(at).now(), at);
        let mut waiting = pin!(Unwaited.sleep(Duration::ZERO));
        let mut context = Context::from_waker(Waker::noop());
        assert!(waiting.as_mut().poll(&mut context).is_pending());
    }

    #[test]
    fn a_connection_says_whether_it_is_secured_and_hands_out_its_answer_as_read() {
        let talking = Talking::default();
        let secured = Opening::Tls.dial("smtp.example.org", 465).unwrap();
        assert!(pollster::block_on(talking.dial(secured)).unwrap().secured());
        let upgraded = Opening::StartTls.dial("smtp.example.org", 587).unwrap();
        let mut stream = pollster::block_on(talking.dial(upgraded)).unwrap();
        assert!(!stream.secured());
        let mut buffer = [0; 4];
        assert_eq!(pollster::block_on(stream.read(&mut buffer)), Ok(4));
        assert_eq!(&buffer, b"220 ");
        let mut rest = [0; 64];
        let read = pollster::block_on(stream.read(&mut rest)).unwrap();
        assert_eq!(&rest[..read], b"preview\r\n");
        pollster::block_on(stream.start_tls()).unwrap();
        assert!(stream.secured());
        pollster::block_on(stream.close());
        assert_eq!(
            talking.taken(),
            [
                Conversation {
                    to: "smtp.example.org:465".to_owned(),
                    opening: Opening::Tls,
                    lines: Vec::new(),
                },
                Conversation {
                    to: "smtp.example.org:587".to_owned(),
                    opening: Opening::StartTls,
                    lines: vec![UPGRADED.to_owned()],
                }
            ]
        );
    }
}
