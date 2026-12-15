//! A scripted `Streams`: each connection reads the replies it was given,
//! in order, and keeps what herald does over it.

use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use herald_ports::{Boxed, Opening, Stream, Streams};
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;

/// Streams whose connections answer each read with the next of its
/// replies, and an empty read, a closed connection, once they run out. It
/// keeps, in order, each connection it opened as `open host:port opening`,
/// each write as `C: ` and its text, secrets as their values, and each
/// upgrade as `TLS`.
#[derive(Debug, Clone, Default)]
pub struct ScriptedStreams {
    replies: Arc<Mutex<Vec<String>>>,
    kept: Arc<Mutex<Vec<String>>>,
    refused: Option<HttpError>,
}

impl ScriptedStreams {
    /// Streams answering with `replies`, each a whole reply.
    #[must_use]
    pub fn new(replies: &[&str]) -> Self {
        Self {
            replies: Arc::new(Mutex::new(
                replies
                    .iter()
                    .rev()
                    .map(|reply| (*reply).to_owned())
                    .collect(),
            )),
            ..Self::default()
        }
    }

    /// Streams refusing every connection with `error`.
    #[must_use]
    pub fn refusing(error: HttpError) -> Self {
        Self {
            refused: Some(error),
            ..Self::default()
        }
    }

    /// What was done over its connections, in order.
    #[must_use]
    pub fn kept(&self) -> Vec<String> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn keep(&self, done: String) {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(done);
    }
}

impl Streams for ScriptedStreams {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        if let Some(error) = &self.refused {
            return Box::pin(ready(Err(error.clone())));
        }
        self.keep(format!("open {host}:{port} {opening:?}"));
        Box::pin(ready(Ok(Box::new(self.clone()) as Box<dyn Stream>)))
    }
}

impl Stream for ScriptedStreams {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        self.keep(format!("C: {}", text.expose().as_str()));
        Box::pin(ready(Ok(())))
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        let next = self
            .replies
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop()
            .unwrap_or_default();
        Box::pin(ready(Ok(next.into_bytes())))
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        self.keep("TLS".to_owned());
        Box::pin(ready(Ok(())))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn each_read_is_the_next_reply_and_an_empty_one_once_they_run_out_and_all_is_kept() {
        let streams = ScriptedStreams::new(&["220 one\r\n", "250 two\r\n"]);
        let mut stream =
            pollster::block_on(streams.open("smtp.example.org", 587, Opening::StartTls)).unwrap();
        assert_eq!(
            pollster::block_on(stream.read()),
            Ok(b"220 one\r\n".to_vec())
        );
        let secret = SecretText::plain("AUTH ").and_secret(Secret::named("SMTP_PASSWORD", "value"));
        assert_eq!(pollster::block_on(stream.write(secret)), Ok(()));
        assert_eq!(pollster::block_on(stream.start_tls()), Ok(()));
        assert_eq!(
            pollster::block_on(stream.read()),
            Ok(b"250 two\r\n".to_vec())
        );
        assert_eq!(pollster::block_on(stream.read()), Ok(Vec::new()));
        assert_eq!(
            streams.kept(),
            ["open smtp.example.org:587 StartTls", "C: AUTH value", "TLS"]
        );
    }

    #[test]
    fn refusing_streams_refuse_every_connection_and_keep_nothing() {
        let late = HttpError::new(
            UnansweredKind::TimedOut,
            &SecretText::plain("smtp.example.org:465"),
            "no answer",
        );
        let streams = ScriptedStreams::refusing(late.clone());
        assert_eq!(
            pollster::block_on(streams.open("smtp.example.org", 465, Opening::Tls)).err(),
            Some(late)
        );
        assert_eq!(streams.kept(), Vec::<String>::new());
    }
}
