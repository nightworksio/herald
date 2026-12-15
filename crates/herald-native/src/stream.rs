use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use herald_ports::{LATE, Outbound};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::http::{duration, provider, trusting};

/// A `Dialer` over tokio's sockets and rustls, verifying each certificate
/// against the Mozilla roots and the config's own beside them, each
/// connection opened within `connect`, each write done within `total`, and
/// everything read before `total` has passed since the last write, or
/// since the connection opened: as a request's answer comes within `total`
/// of its sending (ADR-0094). It connects directly, not through
/// `[http] proxy`, to the addresses a dial is held to where it is held to
/// any, and TLS reads the socket itself, with nothing read ahead of it.
#[derive(Debug, Clone)]
pub struct NativeStreams {
    tls: Arc<ClientConfig>,
    connect: Duration,
    total: Duration,
}

impl NativeStreams {
    /// Streams within `outbound`'s bounds, trusting its roots.
    ///
    /// # Errors
    ///
    /// When TLS cannot be set up with its roots, saying why.
    pub fn new(outbound: &Outbound) -> Result<Self, String> {
        let tls = trusting(provider(), outbound.roots.as_ref()).map_err(|error| {
            format!(
                "TLS for outbound connections could not be set up: {}",
                error.0
            )
        })?;
        Ok(Self {
            tls: Arc::new(tls),
            connect: duration(outbound.connect),
            total: duration(outbound.total),
        })
    }
}

/// A connection, plain or over TLS.
enum Connection {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
    Broken,
}

/// One connection [`NativeStreams`] made.
pub struct NativeStream {
    place: SecretText,
    connection: Connection,
    name: ServerName<'static>,
    tls: Arc<ClientConfig>,
    total: Duration,
    deadline: Instant,
}

impl NativeStream {
    async fn secured(
        tls: Arc<ClientConfig>,
        (name, place): (ServerName<'static>, &SecretText),
        plain: TcpStream,
    ) -> Result<TlsStream<TcpStream>, HttpError> {
        let host = name.to_str().into_owned();
        TlsConnector::from(tls)
            .connect(name, plain)
            .await
            .map_err(|error| {
                HttpError::new(
                    UnansweredKind::Unconnected,
                    place,
                    format!("TLS with {host} failed: {error}"),
                )
            })
    }

    fn failed(&self, unanswered: UnansweredKind, why: impl fmt::Display) -> HttpError {
        HttpError::new(unanswered, &self.place, why.to_string())
    }

    async fn written(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match &mut self.connection {
            Connection::Plain(stream) => {
                stream.write_all(bytes).await?;
                stream.flush().await
            }
            Connection::Tls(stream) => {
                stream.write_all(bytes).await?;
                stream.flush().await
            }
            Connection::Broken => Err(std::io::ErrorKind::NotConnected.into()),
        }
    }

    async fn received(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.connection {
            Connection::Plain(stream) => stream.read(buffer).await,
            Connection::Tls(stream) => stream.read(buffer).await,
            Connection::Broken => Err(std::io::ErrorKind::NotConnected.into()),
        }
    }
}

impl NativeStreams {
    /// A plain connection to where `dial` says, within `connect`.
    async fn connected(&self, dial: &Dial) -> std::io::Result<TcpStream> {
        let port = dial.port();
        let connecting = async {
            match dial.addresses.as_deref() {
                Some(addresses) => {
                    let held: Vec<SocketAddr> = addresses
                        .iter()
                        .map(|address| SocketAddr::new(*address, port))
                        .collect();
                    TcpStream::connect(held.as_slice()).await
                }
                None => TcpStream::connect((dial.host(), port)).await,
            }
        };
        timeout(self.connect, connecting)
            .await
            .unwrap_or(Err(std::io::ErrorKind::TimedOut.into()))
    }
}

impl Dialer for NativeStreams {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let place = dial.place();
        let unconnected = |why: String| HttpError::new(UnansweredKind::Unconnected, &place, why);
        let host = dial.host();
        let name = ServerName::try_from(host.to_owned()).map_err(|_| {
            unconnected(format!(
                "{host} is no name a certificate is verified against"
            ))
        })?;
        let plain = self
            .connected(&dial)
            .await
            .map_err(|error| unconnected(error.to_string()))?;
        let connection = if dial.opens_secured() {
            let secured = timeout(
                self.connect,
                NativeStream::secured(Arc::clone(&self.tls), (name.clone(), &place), plain),
            )
            .await
            .map_err(|_| {
                HttpError::new(
                    UnansweredKind::TimedOut,
                    &place,
                    "TLS did not begin in time",
                )
            })??;
            Connection::Tls(Box::new(secured))
        } else {
            Connection::Plain(plain)
        };
        Ok(Box::new(NativeStream {
            place,
            connection,
            name,
            tls: Arc::clone(&self.tls),
            total: self.total,
            deadline: Instant::now() + self.total,
        }))
    }
}

impl Stream for NativeStream {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        let deadline = self.deadline;
        let read = timeout_at(deadline, self.received(buffer)).await;
        read.map_err(|_| self.failed(UnansweredKind::TimedOut, LATE))?
            .map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        let total = self.total;
        self.deadline = Instant::now() + total;
        let written = timeout(total, self.written(text.expose().as_bytes())).await;
        written
            .map_err(|_| self.failed(UnansweredKind::TimedOut, LATE))?
            .map_err(|error| self.failed(UnansweredKind::Broken, error))
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        let Connection::Plain(plain) = std::mem::replace(&mut self.connection, Connection::Broken)
        else {
            return Err(self.failed(
                UnansweredKind::Broken,
                "the connection is not plain, so it is not upgraded",
            ));
        };
        let secured = timeout(
            self.total,
            Self::secured(
                Arc::clone(&self.tls),
                (self.name.clone(), &self.place),
                plain,
            ),
        )
        .await
        .map_err(|_| self.failed(UnansweredKind::TimedOut, "TLS did not begin in time"))??;
        self.connection = Connection::Tls(Box::new(secured));
        Ok(())
    }

    fn secured(&self) -> bool {
        matches!(self.connection, Connection::Tls(_))
    }

    async fn close(&mut self) {
        let total = self.total;
        let closing = async {
            match std::mem::replace(&mut self.connection, Connection::Broken) {
                Connection::Plain(mut stream) => stream.shutdown().await,
                Connection::Tls(mut stream) => stream.shutdown().await,
                Connection::Broken => Ok(()),
            }
        };
        drop(timeout(total, closing).await);
    }
}

#[cfg(test)]
mod tests;
