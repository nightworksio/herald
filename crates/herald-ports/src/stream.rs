use std::fmt;
use std::future::ready;
use std::net::IpAddr;

use crate::erased::Boxed;
use crate::http::HttpError;
use crate::secret::{SecretText, Segment};

/// How a connection is secured as it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    /// TLS from its first byte, the certificate verified against the host.
    Tls,
    /// Plain, upgraded to TLS in place before anything secret is sent.
    StartTls,
    /// Plain to the end, to a loopback host alone, where nothing it carries
    /// leaves the machine.
    Plain,
}

/// One outbound TCP connection, carrying bytes.
pub trait Stream: Send {
    /// Writes `text`, every secret in it as its value.
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>>;

    /// The bytes it received next; none where the other side closed it.
    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>>;

    /// Upgrades it to TLS in place, the certificate verified against the
    /// host it was opened to.
    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>>;
}

/// What opens outbound TCP connections (ADR-0094).
pub trait Streams: fmt::Debug + Sync {
    /// A connection to `host` at `port`, opened as `opening` says.
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>>;
}

/// Why a host that opens no TCP connection refuses one.
pub const UNSTREAMED: &str = "this host opens no TCP connection, so it sends no email by SMTP; herald doctor --layer names the hosts that do, and every host sends through ses, mailgun, gmail, graph, postmark or resend";

/// The streams of a host that opens no TCP connection: every one refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unstreamed;

impl Streams for Unstreamed {
    fn open<'a>(
        &'a self,
        _: &'a str,
        _: u16,
        _: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        Box::pin(ready(Err(HttpError::Unconnected {
            reason: UNSTREAMED.to_owned(),
        })))
    }
}

/// Whether `host` is a loopback host: `localhost`, or an address of the
/// loopback range.
#[must_use]
pub fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// Streams that open a connection to one host and port alone, plain to the
/// end only where the host is a loopback one, and writing nothing secret
/// over a connection to be upgraded in place before it is (ADR-0007): what
/// a destination may reach, around what its host opens.
#[derive(Debug, Clone, Copy)]
pub struct Fenced<'a> {
    streams: &'a dyn Streams,
    to: Option<(&'a str, u16)>,
}

impl<'a> Fenced<'a> {
    /// `streams`, opening a connection to `to` alone; none where it names
    /// none.
    #[must_use]
    pub fn new(streams: &'a dyn Streams, to: Option<(&'a str, u16)>) -> Self {
        Self { streams, to }
    }
}

impl Streams for Fenced<'_> {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        let Some((to, _)) = self.to.filter(|(to, at)| {
            to.eq_ignore_ascii_case(host)
                && *at == port
                && (opening != Opening::Plain || loopback(host))
        }) else {
            return Box::pin(ready(Err(HttpError::Refused {
                url: format!("{host}:{port}"),
            })));
        };
        Box::pin(async move {
            let stream = self.streams.open(to, port, opening).await?;
            Ok(Box::new(Guarded {
                stream,
                secured: opening != Opening::StartTls,
            }) as Box<dyn Stream>)
        })
    }
}

/// Why a connection not yet upgraded in place refuses to carry a secret.
pub const CLEARTEXT: &str =
    "the connection is not yet upgraded to TLS, so herald sends no secret over it";

/// A connection that writes nothing secret before it is upgraded in place.
struct Guarded {
    stream: Box<dyn Stream>,
    secured: bool,
}

impl Stream for Guarded {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        let secret = text
            .segments()
            .iter()
            .any(|segment| matches!(segment, Segment::Secret(_)));
        if secret && !self.secured {
            return Box::pin(ready(Err(HttpError::Unconnected {
                reason: CLEARTEXT.to_owned(),
            })));
        }
        self.stream.write(text)
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        self.stream.read()
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        Box::pin(async move {
            self.stream.start_tls().await?;
            self.secured = true;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
