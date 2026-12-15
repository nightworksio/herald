use std::collections::VecDeque;
use std::future::{Future, ready};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket, WebSockets};

use crate::lock;

/// One scripted connection: what it receives in turn, or the error opening
/// it fails with.
pub type Connection = Result<Vec<Received>, HttpError>;

/// Sockets that open one scripted connection after another, each after
/// giving the rest of its task a turn: each what it receives in turn,
/// after which it waits for ever, or the error opening it fails with. Once
/// the script is spent, nothing can be reached.
#[derive(Debug, Clone, Default)]
pub struct ScriptedSockets {
    connections: Arc<Mutex<VecDeque<Connection>>>,
    opened: Arc<Mutex<Vec<Handshake>>>,
    sent: Arc<Mutex<Vec<String>>>,
    taking: Option<usize>,
}

/// One connection [`ScriptedSockets`] opened.
#[derive(Debug)]
pub struct ScriptedSocket {
    place: SecretText,
    received: VecDeque<Received>,
    sent: Arc<Mutex<Vec<String>>>,
    taking: Option<usize>,
}

impl ScriptedSockets {
    /// Sockets opening `connections` in turn.
    #[must_use]
    pub fn opening(connections: Vec<Connection>) -> Self {
        Self {
            connections: Arc::new(Mutex::new(connections.into())),
            ..Self::default()
        }
    }

    /// The same sockets, each taking the first `taken` messages sent on it
    /// and refusing every later one.
    #[must_use]
    pub fn refusing_after(self, taken: usize) -> Self {
        Self {
            taking: Some(taken),
            ..self
        }
    }

    /// Every address a connection was opened to, in turn.
    #[must_use]
    pub fn opened(&self) -> Vec<String> {
        lock(&self.opened)
            .iter()
            .map(|handshake| handshake.url.expose().to_string())
            .collect()
    }

    /// Every handshake a connection was opened with, in turn.
    #[must_use]
    pub fn handshakes(&self) -> Vec<Handshake> {
        lock(&self.opened).clone()
    }

    /// Every message sent, in turn, a text with its secrets shown and a
    /// binary one by its length, and each ping and close.
    #[must_use]
    pub fn sent(&self) -> Vec<String> {
        lock(&self.sent).clone()
    }
}

/// A future pending once, its task woken at once, then ready: the turn a
/// real connection gives the rest of its task before it opens.
#[derive(Default)]
struct Turn(bool);

impl Future for Turn {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        context.waker().wake_by_ref();
        Poll::Pending
    }
}

impl WebSockets for ScriptedSockets {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        Turn::default().await;
        lock(&self.opened).push(handshake.clone());
        let next = lock(&self.connections).pop_front();
        let place = handshake.url;
        let received = next.unwrap_or_else(|| {
            Err(HttpError::new(
                UnansweredKind::Unconnected,
                &place,
                "no connection is scripted",
            ))
        })?;
        Ok(Box::new(ScriptedSocket {
            place,
            received: received.into(),
            sent: Arc::clone(&self.sent),
            taking: self.taking,
        }))
    }
}

impl ScriptedSocket {
    /// Keeps `sent`, where the socket still takes what is sent.
    fn keep(&mut self, sent: String) -> Result<(), HttpError> {
        match &mut self.taking {
            Some(0) => {
                return Err(HttpError::new(
                    UnansweredKind::Broken,
                    &self.place,
                    "the connection refuses what is sent",
                ));
            }
            Some(left) => *left -= 1,
            None => {}
        }
        lock(&self.sent).push(sent);
        Ok(())
    }
}

impl WebSocket for ScriptedSocket {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        ready(self.keep(text.expose().to_string()))
    }

    fn send_binary(
        &mut self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), HttpError>> + Send {
        ready(self.keep(format!("binary, {} bytes", bytes.len())))
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        match self.received.pop_front() {
            Some(received) => Ok(received),
            None => std::future::pending().await,
        }
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, HttpError>> + Send {
        ready(self.keep("ping".to_owned()).map(|()| true))
    }

    fn close(&mut self, code: u16) -> impl Future<Output = ()> + Send {
        lock(&self.sent).push(format!("close {code}"));
        ready(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn late() -> HttpError {
        HttpError::new(
            UnansweredKind::TimedOut,
            &SecretText::plain("wss://two"),
            "no answer",
        )
    }

    fn open(sockets: &ScriptedSockets, url: &str) -> Result<Box<dyn DynWebSocket>, HttpError> {
        pollster::block_on(sockets.open(Handshake::new(SecretText::plain(url))))
    }

    #[test]
    fn each_connection_receives_its_messages_and_the_spent_script_reaches_nothing() {
        let sockets = ScriptedSockets::opening(vec![
            Ok(vec![
                Received::Text("a".to_owned()),
                Received::Closed(Some(1000)),
            ]),
            Err(late()),
        ]);
        let mut socket = open(&sockets, "wss://one").unwrap();
        assert_eq!(
            pollster::block_on(socket.receive()),
            Ok(Received::Text("a".to_owned()))
        );
        assert_eq!(
            pollster::block_on(socket.receive()),
            Ok(Received::Closed(Some(1000)))
        );
        assert_eq!(
            pollster::block_on(socket.send(SecretText::plain("b"))),
            Ok(())
        );
        assert_eq!(
            pollster::block_on(socket.send_binary(vec![1, 2, 3])),
            Ok(())
        );
        assert_eq!(pollster::block_on(socket.ping()), Ok(true));
        pollster::block_on(socket.close(1000));
        assert_eq!(
            sockets.sent(),
            ["b", "binary, 3 bytes", "ping", "close 1000"]
        );
        assert_eq!(open(&sockets, "wss://two").err(), Some(late()));
        assert_eq!(
            open(&sockets, "wss://three")
                .err()
                .map(|error| error.unanswered()),
            Some(UnansweredKind::Unconnected)
        );
        assert_eq!(sockets.opened(), ["wss://one", "wss://two", "wss://three"]);
        assert_eq!(
            sockets.handshakes(),
            ["wss://one", "wss://two", "wss://three"]
                .map(|url| Handshake::new(SecretText::plain(url)))
        );
    }

    #[test]
    fn refusing_sockets_refuse_every_message_after_those_they_take() {
        let sockets = ScriptedSockets::opening(vec![Ok(Vec::new())]).refusing_after(1);
        let mut socket = open(&sockets, "wss://one").unwrap();
        assert!(pollster::block_on(socket.send(SecretText::plain("a"))).is_ok());
        assert!(pollster::block_on(socket.send(SecretText::plain("b"))).is_err());
        assert!(pollster::block_on(socket.ping()).is_err());
        assert_eq!(sockets.sent(), ["a"]);
    }

    #[test]
    fn a_connection_whose_messages_are_spent_waits_for_ever() {
        let sockets = ScriptedSockets::opening(vec![Ok(Vec::new())]);
        let mut socket = open(&sockets, "wss://one").unwrap();
        let waker = std::task::Waker::noop();
        let mut context = std::task::Context::from_waker(waker);
        let mut receiving = std::pin::pin!(socket.receive());
        assert!(receiving.as_mut().poll(&mut context).is_pending());
    }

    #[test]
    fn a_connection_opens_after_its_task_has_had_a_turn() {
        let sockets = ScriptedSockets::opening(vec![Ok(Vec::new())]);
        let waker = std::task::Waker::noop();
        let mut context = std::task::Context::from_waker(waker);
        let mut opening =
            std::pin::pin!(sockets.open(Handshake::new(SecretText::plain("wss://one"))));
        assert!(opening.as_mut().poll(&mut context).is_pending());
        assert_eq!(sockets.opened(), Vec::<String>::new());
        assert!(opening.as_mut().poll(&mut context).is_ready());
        assert_eq!(sockets.opened(), ["wss://one"]);
    }
}
