use std::future::{Future, ready};
use std::net::IpAddr;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_socket::{Dial, Dialer, DynDialer, DynStream, Guarded, NotADial};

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

impl Opening {
    /// A connection to `host` at `port`, opened as this says: TLS from the
    /// first byte, plain and writing no secret until it is upgraded in
    /// place, or plain to the end, secrets and all.
    ///
    /// # Errors
    ///
    /// Where `host` is neither a host name nor an address, or `port` is 0,
    /// as [`NotADial`] says.
    pub fn dial(self, host: &str, port: u16) -> Result<Dial, NotADial> {
        match self {
            Self::Tls => Dial::tls(host, port),
            Self::StartTls => Dial::plain(host, port),
            Self::Plain => Dial::plain(host, port).map(Dial::cleartext_allowed),
        }
    }

    /// How `dial` opens.
    #[must_use]
    pub const fn of(dial: &Dial) -> Self {
        if dial.opens_secured() {
            Self::Tls
        } else if dial.allows_cleartext() {
            Self::Plain
        } else {
            Self::StartTls
        }
    }
}

/// Why a host that opens no TCP connection refuses one.
pub const UNSTREAMED: &str = "this host opens no TCP connection, so it sends no email by SMTP; herald doctor --layer names the hosts that do, and every host sends through ses, mailgun, gmail, graph, postmark or resend";

/// The connections of a host that opens no TCP connection: every one
/// refused.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unstreamed;

impl Dialer for Unstreamed {
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        ready(Err(HttpError::new(
            UnansweredKind::Unconnected,
            &dial.place(),
            UNSTREAMED,
        )))
    }
}

/// Moves what of `held` fits into `buffer` there, from its front, and
/// answers how many bytes it moved: how a connection that holds what it
/// received hands it out a read at a time.
pub fn handed_out(held: &mut Vec<u8>, buffer: &mut [u8]) -> usize {
    let taken = held.len().min(buffer.len());
    for (into, byte) in buffer.iter_mut().zip(held.drain(..taken)) {
        *into = byte;
    }
    taken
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

/// Connections to one host and port alone, secured as its destination
/// says, plain to the end only where the host is a loopback one, and
/// writing nothing secret over a connection to be upgraded in place before
/// it is (ADR-0007): what a destination may reach, around what its host
/// opens.
pub struct Fenced<'a> {
    dialer: &'a dyn DynDialer,
    to: Option<Dial>,
}

impl<'a> Fenced<'a> {
    /// `dialer`, making a connection to `to` alone, as it opens; none where
    /// it names none.
    #[must_use]
    pub fn new(dialer: &'a dyn DynDialer, to: Option<Dial>) -> Self {
        Self { dialer, to }
    }

    /// The fence's own dial, held to the addresses `dial` is held to, where
    /// `dial` goes where the fence lets a connection go and opens as it
    /// says.
    ///
    /// # Errors
    ///
    /// Where it does not, refused as a host out of reach.
    fn admitted(&self, dial: Dial) -> Result<Dial, HttpError> {
        let Some(to) = self.to.as_ref().filter(|to| {
            to.host().eq_ignore_ascii_case(dial.host())
                && to.port() == dial.port()
                && Opening::of(to) == Opening::of(&dial)
                && (Opening::of(&dial) != Opening::Plain || loopback(dial.host()))
        }) else {
            return Err(out_of_reach(&dial.place()));
        };
        let mut admitted = to.clone();
        admitted.addresses = dial.addresses;
        Ok(admitted)
    }
}

impl Dialer for Fenced<'_> {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let dial = self.admitted(dial)?;
        let stream = self.dialer.dial(dial.clone()).await?;
        Ok(Box::new(Guarded::stream(stream, &dial)))
    }
}

#[cfg(test)]
mod tests;
