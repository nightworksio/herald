use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use herald_compose::{SocketReach, unqueried};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Guarded, Handshake, Received, WebSocket, WebSockets};
use rustls::ClientConfig;
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream};

use crate::http::{BuildError, provider, tls};

/// `WebSockets` over `tokio-tungstenite` with rustls and the Mozilla roots,
/// opening `wss` connections under the domains it is given alone, and plain
/// `ws` only on a loopback host (ADR-0007), each to the URL of its
/// handshake alone, reading no message longer than its handshake's most,
/// and writing no secret over a `ws` connection unless its handshake
/// allows cleartext. A connection that hears nothing for its silence is
/// pinged, and taken as broken off where it hears nothing for as long
/// again; one that does not open within its silence is not opened.
#[derive(Debug, Clone)]
pub struct NativeSockets {
    reach: SocketReach,
    tls: Arc<ClientConfig>,
    silence: Duration,
}

/// One connection [`NativeSockets`] opened.
#[derive(Debug)]
pub struct NativeSocket {
    place: SecretText,
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    silence: Duration,
    heard: Instant,
    pinged: bool,
    closed: bool,
}

impl NativeSockets {
    /// Sockets reaching only hosts under `domains`, each connection pinged
    /// after `silence` and lost after as long again.
    ///
    /// # Errors
    ///
    /// When TLS cannot be set up.
    pub fn under<'a>(
        domains: impl IntoIterator<Item = &'a str>,
        silence: Duration,
    ) -> Result<Self, BuildError> {
        Ok(Self {
            reach: SocketReach::under(domains),
            tls: Arc::new(tls(provider())?),
            silence,
        })
    }
}

impl WebSockets for NativeSockets {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        let parsed = self.reach.admitted(&handshake)?;
        let place = unqueried(&handshake.url.expose());
        let broken = |why: &dyn std::fmt::Display| {
            HttpError::new(UnansweredKind::Broken, &place, why.to_string())
        };
        let config = WebSocketConfig::default().max_message_size(Some(handshake.most));
        let connecting = tokio_tungstenite::connect_async_tls_with_config(
            parsed.as_str(),
            Some(config),
            false,
            Some(Connector::Rustls(Arc::clone(&self.tls))),
        );
        let (stream, _) = timeout(self.silence, connecting)
            .await
            .map_err(|_| broken(&format_args!("it did not open within {:?}", self.silence)))?
            .map_err(|error| broken(&error))?;
        let socket = NativeSocket {
            place,
            stream,
            silence: self.silence,
            heard: Instant::now(),
            pinged: false,
            closed: false,
        };
        Ok(Box::new(Guarded::socket(socket, &handshake)))
    }
}

impl NativeSocket {
    fn broken(&self, why: impl std::fmt::Display) -> HttpError {
        HttpError::new(UnansweredKind::Broken, &self.place, why.to_string())
    }

    async fn sent(&mut self, message: Message) -> Result<(), HttpError> {
        let sent = self.stream.send(message).await;
        sent.map_err(|error| self.broken(error))
    }
}

impl WebSocket for NativeSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.sent(Message::text(text.expose().to_string())).await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        self.sent(Message::binary(bytes)).await
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        if self.closed {
            return Ok(Received::Closed(None));
        }
        loop {
            let message = match timeout_at(self.heard + self.silence, self.stream.next()).await {
                Err(_) if self.pinged => {
                    let silence = self.silence;
                    return Err(self.broken(format_args!(
                        "nothing was heard within {silence:?} of a ping"
                    )));
                }
                Err(_) => {
                    self.pinged = true;
                    self.heard = Instant::now();
                    let _ = self.ping().await;
                    continue;
                }
                Ok(Some(Ok(message))) => message,
                Ok(Some(Err(Error::ConnectionClosed | Error::AlreadyClosed)) | None) => {
                    self.closed = true;
                    return Ok(Received::Closed(None));
                }
                Ok(Some(Err(error))) => return Err(self.broken(error)),
            };
            self.heard = Instant::now();
            self.pinged = false;
            return Ok(match message {
                Message::Text(text) => Received::Text(text.as_str().to_owned()),
                Message::Binary(bytes) => Received::Binary(bytes.to_vec()),
                Message::Close(close) => {
                    self.closed = true;
                    Received::Closed(close.map(|close| u16::from(close.code)))
                }
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => Received::Heard,
            });
        }
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        self.sent(Message::Ping(Vec::new().into()))
            .await
            .map(|()| true)
    }

    async fn close(&mut self, code: u16) {
        let close = CloseFrame {
            code: code.into(),
            reason: "".into(),
        };
        drop(self.stream.close(Some(close)).await);
    }
}

#[cfg(test)]
mod tests;
