//! A scripted `Streams`: each connection reads the replies it was given,
//! in order, and keeps what herald does over it.

use std::future::ready;
use std::sync::{Arc, Mutex, PoisonError};

use herald_ports::{Boxed, HttpError, Opening, SecretText, Stream, Streams};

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
        self.keep(format!("C: {}", text.expose()));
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
