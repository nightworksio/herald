use std::time::Duration;

use herald_ports::{LATE, Outbound};
use lunarlight_egress::{Egress, Policy, Proxy};
use lunarlight_egress_tokio::{Native, SystemResolver};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};
use tokio::time::{Instant, timeout, timeout_at};

/// A `Dialer` over Lunarlight's tokio egress, verifying each certificate
/// against the Mozilla roots and the config's own beside them, each
/// connection opened within `connect`, each write done within `total`, and
/// everything read before `total` has passed since the last write, or
/// since the connection opened: as a request's answer comes within `total`
/// of its sending (ADR-0094). It connects directly, not through
/// `[http] proxy`, to the addresses a dial is held to where it is held to
/// any, and TLS reads the socket itself, with nothing read ahead of it.
#[derive(Debug, Clone)]
pub struct NativeStreams {
    streams: Egress<Native, SystemResolver>,
    total: Duration,
}

impl NativeStreams {
    /// Streams within `outbound`'s bounds, trusting its roots.
    ///
    /// # Errors
    ///
    /// When TLS cannot be set up with its roots, saying why.
    pub fn new(outbound: &Outbound) -> Result<Self, String> {
        let policy = outbound.policy();
        let total = policy.total.get();
        let streams = lunarlight_egress_tokio::client(Policy {
            proxy: Proxy::Direct,
            ..policy
        })
        .map_err(|error| format!("TLS for outbound connections could not be set up: {error}"))?;
        Ok(Self { streams, total })
    }
}

/// One connection [`NativeStreams`] made, held to its bounds.
pub struct NativeStream {
    place: SecretText,
    stream: Box<dyn DynStream>,
    total: Duration,
    deadline: Instant,
}

impl NativeStream {
    fn late(&self, why: &str) -> HttpError {
        HttpError::new(UnansweredKind::TimedOut, &self.place, why)
    }
}

impl Dialer for NativeStreams {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let place = dial.place();
        let stream = self.streams.dial(dial).await?;
        Ok(Box::new(NativeStream {
            place,
            stream,
            total: self.total,
            deadline: Instant::now() + self.total,
        }))
    }
}

impl Stream for NativeStream {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        let read = timeout_at(self.deadline, self.stream.read(buffer)).await;
        read.map_err(|_| self.late(LATE))?
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        self.deadline = Instant::now() + self.total;
        let written = timeout(self.total, self.stream.write(text)).await;
        written.map_err(|_| self.late(LATE))?
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        let secured = timeout(self.total, self.stream.start_tls()).await;
        secured.map_err(|_| self.late("TLS did not begin in time"))?
    }

    fn secured(&self) -> bool {
        self.stream.secured()
    }

    async fn close(&mut self) {
        drop(timeout(self.total, self.stream.close()).await);
    }
}

#[cfg(test)]
mod tests;
