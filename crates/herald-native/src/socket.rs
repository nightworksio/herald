use std::time::Duration;

use herald_compose::{SocketReach, unqueried};
use lunarlight_clock::Timeout;
use lunarlight_egress::{Egress, Outward, Policy};
use lunarlight_egress_tokio::{BuildError, Native, SystemResolver};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket, WebSockets};
use tokio::time::{Instant, timeout_at};

/// `WebSockets` over Lunarlight's tokio egress, opening `wss` connections
/// under the domains it is given alone, and plain `ws` only on a loopback
/// host (ADR-0007), each directly, to the URL of its handshake alone. A
/// connection that does not open within its silence is not opened, and one
/// that hears nothing for its silence is pinged, and taken as broken off
/// where it hears nothing for as long again.
#[derive(Debug, Clone)]
pub struct NativeSockets {
    reach: SocketReach,
    sockets: Egress<Native, SystemResolver>,
    silence: Duration,
}

/// One connection [`NativeSockets`] opened, held to its silence. A read
/// that broke off is the last: each after it says the socket closed.
pub struct NativeSocket {
    place: SecretText,
    socket: Box<dyn DynWebSocket>,
    silence: Duration,
    heard: Instant,
    pinged: bool,
    ended: bool,
}

impl NativeSockets {
    /// Sockets reaching only hosts under `domains`, each connection opened
    /// within `silence`, pinged after it and lost after as long again.
    ///
    /// # Errors
    ///
    /// When TLS cannot be set up.
    pub fn under<'a>(
        domains: impl IntoIterator<Item = &'a str>,
        silence: Duration,
    ) -> Result<Self, BuildError> {
        let policy = Policy {
            connect: Timeout::new(silence).unwrap_or(Policy::STANDARD.connect),
            ..Policy::STANDARD
        }
        .outward(Outward::InternalAllowed);
        Ok(Self {
            reach: SocketReach::under(domains),
            sockets: lunarlight_egress_tokio::client(policy)?,
            silence,
        })
    }
}

impl WebSockets for NativeSockets {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        self.reach.admitted(&handshake)?;
        let place = unqueried(&handshake.url.expose());
        let socket = self.sockets.open(handshake).await?;
        Ok(Box::new(NativeSocket {
            place,
            socket,
            silence: self.silence,
            heard: Instant::now(),
            pinged: false,
            ended: false,
        }))
    }
}

impl WebSocket for NativeSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.socket.send(text).await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        self.socket.send_binary(bytes).await
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        if self.ended {
            return Ok(Received::Closed(None));
        }
        loop {
            let Ok(received) = timeout_at(self.heard + self.silence, self.socket.receive()).await
            else {
                if self.pinged {
                    let silence = self.silence;
                    let why = format!("nothing was heard within {silence:?} of a ping");
                    return Err(HttpError::new(UnansweredKind::Broken, &self.place, why));
                }
                self.pinged = true;
                self.heard = Instant::now();
                let _ = self.socket.ping().await;
                continue;
            };
            self.heard = Instant::now();
            self.pinged = false;
            self.ended = received.is_err();
            return received;
        }
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        self.socket.ping().await
    }

    async fn close(&mut self, code: u16) {
        self.socket.close(code).await;
    }
}

#[cfg(test)]
mod tests;
