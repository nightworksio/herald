//! The sessions a route that sends over a connection of its own would
//! hold, kept line by line and sent nowhere (ADR-0094, ADR-0095).

use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use herald_ports::{Boxed, Opening, Stream, Streams};
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;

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

/// `Streams` that connect nowhere: each connection answers as a server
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

impl Streams for Talking {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Conversation {
                to: format!("{host}:{port}"),
                opening,
                lines: Vec::new(),
            });
        Box::pin(ready(Ok(Box::new(Talked {
            talking: self.clone(),
            answer: GREETING.to_owned(),
            prompts: 0,
        }) as Box<dyn Stream>)))
    }
}

/// What the server greets herald with.
const GREETING: &str = "220 preview\r\n";

/// What the server answers `EHLO` with: everything herald asks for.
const OFFERED: &str =
    "250-preview\r\n250-STARTTLS\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 SMTPUTF8\r\n";

/// One connection [`Talking`] opened.
struct Talked {
    talking: Talking,
    answer: String,
    prompts: u8,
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
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        let shown = text.redacted();
        let first = text.expose();
        self.answer = self
            .answering(first.lines().next().unwrap_or_default())
            .to_owned();
        for line in shown.trim_end_matches("\r\n").split("\r\n") {
            self.talking.noted(line.to_owned());
        }
        Box::pin(ready(Ok(())))
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        Box::pin(ready(Ok(std::mem::take(&mut self.answer).into_bytes())))
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        self.talking.noted(UPGRADED.to_owned());
        Box::pin(ready(Ok(())))
    }
}
