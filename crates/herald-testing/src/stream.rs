//! A scripted `Dialer`: each connection reads the replies it was given,
//! in order, and keeps what herald does over it.

use std::future::{Future, pending, ready};
use std::sync::{Arc, Mutex, PoisonError};

use herald_ports::{Opening, handed_out};
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};

/// A dialer whose connections answer each read with the next of its
/// replies, as much of it as the read takes, and once they run out an
/// empty read, a closed connection, or, where it is silent, no answer at
/// all. It keeps, in order, each connection it made as
/// `open host:port opening`, each write as `C: ` and its text, secrets as
/// their values, each upgrade as `TLS` and each close as `closed`.
#[derive(Debug, Clone, Default)]
pub struct ScriptedStreams {
    replies: Arc<Mutex<Vec<Vec<u8>>>>,
    kept: Arc<Mutex<Vec<String>>>,
    refused: Option<HttpError>,
    secured: bool,
    silent: bool,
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
                    .map(|reply| reply.as_bytes().to_vec())
                    .collect(),
            )),
            ..Self::default()
        }
    }

    /// Streams answering with `replies`, each a whole reply, and then
    /// saying nothing, the connection held open.
    #[must_use]
    pub fn silent(replies: &[&str]) -> Self {
        Self {
            silent: true,
            ..Self::new(replies)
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

impl Dialer for ScriptedStreams {
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        if let Some(error) = &self.refused {
            return ready(Err(error.clone()));
        }
        let opening = Opening::of(&dial);
        self.keep(format!("open {}:{} {opening:?}", dial.host(), dial.port()));
        ready(Ok(Box::new(Self {
            secured: dial.opens_secured(),
            ..self.clone()
        }) as Box<dyn DynStream>))
    }
}

impl Stream for ScriptedStreams {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> + Send {
        let mut replies = self.replies.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = replies.pop().map(|mut next| {
            let taken = handed_out(&mut next, buffer);
            replies.extend((!next.is_empty()).then_some(next));
            taken
        });
        let silent = self.silent;
        async move {
            match taken {
                Some(taken) => Ok(taken),
                None if silent => pending().await,
                None => Ok(0),
            }
        }
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.keep(format!("C: {}", text.expose().as_str()));
        ready(Ok(()))
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> + Send {
        self.keep("TLS".to_owned());
        self.secured = true;
        ready(Ok(()))
    }

    fn secured(&self) -> bool {
        self.secured
    }

    fn close(&mut self) -> impl Future<Output = ()> + Send {
        self.keep("closed".to_owned());
        ready(())
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use lunarlight_http::UnansweredKind;
    use lunarlight_secret::Secret;

    use super::*;

    fn read(stream: &mut dyn DynStream, most: usize) -> Vec<u8> {
        let mut buffer = vec![0; most];
        let read = pollster::block_on(stream.read(&mut buffer)).unwrap();
        buffer.truncate(read);
        buffer
    }

    /// What one read of `stream` answers when first asked, without
    /// waiting for an answer that does not come.
    fn polled(stream: &mut dyn DynStream) -> Poll<Result<usize, HttpError>> {
        let mut buffer = [0; 8];
        let mut reading = pin!(stream.read(&mut buffer));
        reading
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn each_read_is_the_next_reply_and_an_empty_one_once_they_run_out_and_all_is_kept() {
        let streams = ScriptedStreams::new(&["220 one\r\n", "250 two\r\n"]);
        let dial = Opening::StartTls.dial("smtp.example.org", 587).unwrap();
        let mut stream = pollster::block_on(streams.dial(dial)).unwrap();
        assert_eq!(read(&mut *stream, 64), b"220 one\r\n");
        assert!(!stream.secured());
        let secret = SecretText::plain("AUTH ").and_secret(Secret::named("SMTP_PASSWORD", "value"));
        assert_eq!(pollster::block_on(stream.write(secret)), Ok(()));
        assert_eq!(pollster::block_on(stream.start_tls()), Ok(()));
        assert!(stream.secured());
        assert_eq!(read(&mut *stream, 4), b"250 ");
        assert_eq!(read(&mut *stream, 64), b"two\r\n");
        assert_eq!(polled(&mut *stream), Poll::Ready(Ok(0)));
        pollster::block_on(stream.close());
        assert_eq!(
            streams.kept(),
            [
                "open smtp.example.org:587 StartTls",
                "C: AUTH value",
                "TLS",
                "closed"
            ]
        );
        let secured =
            pollster::block_on(streams.dial(Opening::Tls.dial("smtp.example.org", 465).unwrap()))
                .unwrap();
        assert!(secured.secured());
    }

    #[test]
    fn silent_streams_answer_their_replies_and_then_nothing() {
        let streams = ScriptedStreams::silent(&["220 one\r\n"]);
        let dial = Opening::Tls.dial("smtp.example.org", 465).unwrap();
        let mut stream = pollster::block_on(streams.dial(dial)).unwrap();
        assert_eq!(read(&mut *stream, 64), b"220 one\r\n");
        assert_eq!(polled(&mut *stream), Poll::Pending);
    }

    #[test]
    fn refusing_streams_refuse_every_connection_and_keep_nothing() {
        let late = HttpError::new(
            UnansweredKind::TimedOut,
            &SecretText::plain("smtp.example.org:465"),
            "no answer",
        );
        let streams = ScriptedStreams::refusing(late.clone());
        let dial = Opening::Tls.dial("smtp.example.org", 465).unwrap();
        assert_eq!(pollster::block_on(streams.dial(dial)).err(), Some(late));
        assert_eq!(streams.kept(), Vec::<String>::new());
    }
}
