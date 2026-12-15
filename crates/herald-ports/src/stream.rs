use std::fmt;
use std::future::ready;
use std::net::IpAddr;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::{SecretText, Segment};

use crate::erased::Boxed;
use crate::http::out_of_reach;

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

/// Where a destination's connections go, and how each is secured as it
/// opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dial<'a> {
    /// The host.
    pub host: &'a str,
    /// The port.
    pub port: u16,
    /// How each connection is secured as it opens.
    pub opening: Opening,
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

/// Where a connection to `host` at `port` goes, as an error names it.
#[must_use]
pub fn dialled(host: &str, port: u16) -> SecretText {
    SecretText::plain(format!("{host}:{port}"))
}

/// Why a host that opens no TCP connection refuses one.
pub const UNSTREAMED: &str = "this host opens no TCP connection, so it sends no email by SMTP; herald doctor --layer names the hosts that do, and every host sends through ses, mailgun, gmail, graph, postmark or resend";

/// The streams of a host that opens no TCP connection: every one refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unstreamed;

impl Streams for Unstreamed {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        _: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        Box::pin(ready(Err(HttpError::new(
            UnansweredKind::Unconnected,
            &dialled(host, port),
            UNSTREAMED,
        ))))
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

/// Streams that open a connection to one host and port alone, secured as
/// its destination says, plain to the end only where the host is a
/// loopback one, and writing nothing secret
/// over a connection to be upgraded in place before it is (ADR-0007): what
/// a destination may reach, around what its host opens.
#[derive(Debug, Clone, Copy)]
pub struct Fenced<'a> {
    streams: &'a dyn Streams,
    to: Option<Dial<'a>>,
}

impl<'a> Fenced<'a> {
    /// `streams`, opening a connection to `to` alone, as it opens; none
    /// where it names none.
    #[must_use]
    pub fn new(streams: &'a dyn Streams, to: Option<Dial<'a>>) -> Self {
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
        let Some(to) = self.to.filter(|to| {
            to.host.eq_ignore_ascii_case(host)
                && to.port == port
                && to.opening == opening
                && (opening != Opening::Plain || loopback(host))
        }) else {
            return Box::pin(ready(Err(out_of_reach(&dialled(host, port)))));
        };
        Box::pin(async move {
            let stream = self.streams.open(to.host, port, opening).await?;
            Ok(Box::new(Guarded {
                stream,
                place: dialled(to.host, port),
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
    place: SecretText,
    secured: bool,
}

impl Stream for Guarded {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        let secret = text
            .segments()
            .iter()
            .any(|segment| matches!(segment, Segment::Secret(_)));
        if secret && !self.secured {
            return Box::pin(ready(Err(HttpError::new(
                UnansweredKind::Unconnected,
                &self.place,
                CLEARTEXT,
            ))));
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
