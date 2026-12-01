use std::sync::Arc;
use std::time::Duration;

use herald_ports::{Boxed, HttpError, Opening, Outbound, SecretText, Stream, Streams};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::http::{duration, trusting};

/// The most bytes one read takes.
const READ: usize = 8_192;

/// `Streams` over tokio's sockets and rustls, verifying each certificate
/// against the Mozilla roots and the config's own beside them, each
/// connection opened within `connect`, each write done within `total`, and
/// everything read before `total` has passed since the last write, or
/// since the connection opened: as a request's answer comes within `total`
/// of its sending (ADR-0094). It connects directly, not through
/// `[http] proxy`, and TLS reads the socket itself, with nothing read
/// ahead of it.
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
        let tls = trusting(
            rustls::crypto::ring::default_provider(),
            outbound.roots.as_ref(),
        )
        .map_err(|error| {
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

/// One connection [`NativeStreams`] opened.
pub struct NativeStream {
    connection: Connection,
    name: ServerName<'static>,
    tls: Arc<ClientConfig>,
    total: Duration,
    deadline: Instant,
}

impl NativeStream {
    async fn secured(
        tls: Arc<ClientConfig>,
        name: ServerName<'static>,
        plain: TcpStream,
    ) -> Result<TlsStream<TcpStream>, HttpError> {
        let host = name.to_str().into_owned();
        TlsConnector::from(tls)
            .connect(name, plain)
            .await
            .map_err(|error| HttpError::Unconnected {
                reason: format!("TLS with {host} failed: {error}"),
            })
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

impl Streams for NativeStreams {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        Box::pin(async move {
            let name =
                ServerName::try_from(host.to_owned()).map_err(|_| HttpError::Unconnected {
                    reason: format!("{host} is no name a certificate is verified against"),
                })?;
            let plain = timeout(self.connect, TcpStream::connect((host, port)))
                .await
                .unwrap_or(Err(std::io::ErrorKind::TimedOut.into()))
                .map_err(|error| HttpError::Unconnected {
                    reason: format!("{host}:{port}: {error}"),
                })?;
            let connection = match opening {
                Opening::Tls => {
                    let secured = timeout(
                        self.connect,
                        NativeStream::secured(Arc::clone(&self.tls), name.clone(), plain),
                    )
                    .await
                    .map_err(|_| HttpError::TimedOut)??;
                    Connection::Tls(Box::new(secured))
                }
                Opening::StartTls | Opening::Plain => Connection::Plain(plain),
            };
            Ok(Box::new(NativeStream {
                connection,
                name,
                tls: Arc::clone(&self.tls),
                total: self.total,
                deadline: Instant::now() + self.total,
            }) as Box<dyn Stream>)
        })
    }
}

impl Stream for NativeStream {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        Box::pin(async move {
            let total = self.total;
            self.deadline = Instant::now() + total;
            timeout(total, self.written(text.expose().as_bytes()))
                .await
                .map_err(|_| HttpError::TimedOut)?
                .map_err(HttpError::unreachable)
        })
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        Box::pin(async move {
            let mut buffer = vec![0; READ];
            let deadline = self.deadline;
            let read = timeout_at(deadline, self.received(&mut buffer))
                .await
                .map_err(|_| HttpError::TimedOut)?
                .map_err(HttpError::unreachable)?;
            buffer.truncate(read);
            Ok(buffer)
        })
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        Box::pin(async move {
            let Connection::Plain(plain) =
                std::mem::replace(&mut self.connection, Connection::Broken)
            else {
                return Err(HttpError::unreachable(
                    "the connection is not plain, so it is not upgraded",
                ));
            };
            let secured = timeout(
                self.total,
                Self::secured(Arc::clone(&self.tls), self.name.clone(), plain),
            )
            .await
            .map_err(|_| HttpError::TimedOut)??;
            self.connection = Connection::Tls(Box::new(secured));
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
