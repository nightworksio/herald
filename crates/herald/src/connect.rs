//! What makes herald's connections: the native binary's, or whatever a
//! test or another host hands [`crate::run_until`].

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use herald_flows::Missed;
use herald_native::public_http;
use herald_ports::{Base, Handed, Heard, Outbound, Scrubs as _};
use lunarlight_http::{Http, HttpError, Request, Response};
use lunarlight_redact::Learned;

use crate::worded;

type Sending<'a> = Pin<Box<dyn Future<Output = Result<Response, HttpError>> + Send + 'a>>;

trait Sends: Send + Sync {
    fn sending(&self, request: Request) -> Sending<'_>;
}

impl<H: Http + Send> Sends for H {
    fn sending(&self, request: Request) -> Sending<'_> {
        Box::pin(self.send(request))
    }
}

/// One base URL's `Http`, whatever reaches it.
#[derive(Clone)]
pub struct Connection(Arc<dyn Sends>);

impl Connection {
    /// The connection `http` makes.
    pub fn new(http: impl Http + Send + 'static) -> Self {
        Self(Arc::new(http))
    }
}

impl Http for Connection {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.0.sending(request)
    }
}

/// A function making a connection to what a base reaches within outbound
/// bounds.
type Making<'a> = &'a (dyn Fn(Base<'_>, &Outbound) -> Result<Connection, String> + Send + Sync);

/// A function making a connection to a base URL that bounds no answer's
/// time.
type Waiting<'a> = &'a (dyn Fn(&str, &Outbound) -> Result<Connection, String> + Send + Sync);

/// What makes connections: to a base URL's origin, each request bounded in
/// time, and to Lambda's runtime API, which holds a request open until an
/// invocation arrives; each secret a request carries made known to the
/// scrubber the run's output shares, where it has one, and each request
/// heard by what hears the run for its log's `debug` lines (ADR-0089);
/// with what hears an activity entry the run could not keep, where the
/// run's output has one (ADR-0099); and whether a request herald sends
/// again waits on Tokio's clock, or is not sent again (ADR-0125).
pub struct Connector<'a> {
    reaching: Making<'a>,
    waiting: Waiting<'a>,
    outbound: Outbound,
    scrubber: Option<Learned>,
    handed: Option<Handed>,
    heard: Heard,
    missed: Option<Missed>,
    paced: bool,
}

/// A connection that makes each secret a request carries known to
/// `scrubber`, where there is one, before it sends it, and has `heard`
/// hear it.
struct Watched {
    connection: Connection,
    scrubber: Option<Learned>,
    heard: Heard,
}

impl Http for Watched {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(scrubber) = &self.scrubber {
            scrubber.sent_in(&request);
        }
        self.heard.sending(&self.connection, request).await
    }
}

impl<'a> Connector<'a> {
    /// Connections made by `reaching`, and by `waiting` for Lambda's
    /// runtime API, within the bounds no config sets.
    #[must_use]
    pub const fn new(reaching: Making<'a>, waiting: Waiting<'a>) -> Self {
        Self {
            reaching,
            waiting,
            outbound: Outbound::STANDARD,
            scrubber: None,
            handed: None,
            heard: Heard::DEAF,
            missed: None,
            paced: false,
        }
    }

    /// The same connections, a request herald sends again waiting on
    /// Tokio's clock between two sendings (ADR-0125).
    #[must_use]
    pub const fn paced(mut self) -> Self {
        self.paced = true;
        self
    }

    /// The same connections, within `outbound`.
    #[must_use]
    pub fn within(&self, outbound: Outbound) -> Self {
        Self {
            reaching: self.reaching,
            waiting: self.waiting,
            outbound,
            scrubber: self.scrubber.clone(),
            handed: self.handed.clone(),
            heard: self.heard.clone(),
            missed: self.missed.clone(),
            paced: self.paced,
        }
    }

    /// The same connections, each secret a request carries made known to
    /// `scrubber`.
    #[must_use]
    pub fn scrubbing(self, scrubber: Learned) -> Self {
        Self {
            scrubber: Some(scrubber),
            ..self
        }
    }

    /// The same connections, what the run shows a person on purpose handed
    /// to `handed`, which the run's output leaves where it stands alone.
    #[must_use]
    pub(crate) fn handing(self, handed: Handed) -> Self {
        Self {
            handed: Some(handed),
            ..self
        }
    }

    /// `value`, shown to a person on purpose, handed to what the run's
    /// output leaves where it stands alone, where the run's output has one.
    pub(crate) fn hand(&self, value: &str) {
        if let Some(handed) = &self.handed {
            handed.hand(value);
        }
    }

    /// The same connections, each request heard by `heard`.
    #[must_use]
    pub fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
    }

    /// The same connections, an activity entry the run could not keep
    /// heard by `missed`.
    #[must_use]
    pub fn missing(self, missed: Missed) -> Self {
        Self {
            missed: Some(missed),
            ..self
        }
    }

    /// What hears an activity entry the run could not keep, where the
    /// run's output has one.
    #[must_use]
    pub fn missed(&self) -> Option<Missed> {
        self.missed.clone()
    }

    /// Whether a request herald sends again waits on Tokio's clock.
    #[must_use]
    pub const fn is_paced(&self) -> bool {
        self.paced
    }

    /// The scrubber the run's output shares, where it has one.
    #[must_use]
    pub fn scrubber(&self) -> Option<Learned> {
        self.scrubber.clone()
    }

    /// What hears each request its connections send.
    #[must_use]
    pub fn heard(&self) -> Heard {
        self.heard.clone()
    }

    /// `connection`, scrubbed and heard as the connector says.
    fn scrubbed(&self, connection: Connection) -> Connection {
        Connection::new(Watched {
            connection,
            scrubber: self.scrubber.clone(),
            heard: self.heard.clone(),
        })
    }

    /// The connection to `base`.
    ///
    /// # Errors
    ///
    /// When `base` may not be reached.
    pub fn reach(&self, base: &str) -> Result<Connection, String> {
        self.reach_within(Base::At(base), &self.outbound)
    }

    /// The connection to `base`, within `outbound`.
    ///
    /// # Errors
    ///
    /// When `base` may not be reached.
    pub(crate) fn reach_within(
        &self,
        base: Base<'_>,
        outbound: &Outbound,
    ) -> Result<Connection, String> {
        (self.reaching)(base, outbound).map(|connection| self.scrubbed(connection))
    }

    pub(crate) fn wait(&self, base: &str) -> Result<Connection, String> {
        (self.waiting)(base, &self.outbound).map(|connection| self.scrubbed(connection))
    }
}

/// The native binary's connections.
pub const NATIVE: Connector<'static> = Connector::new(&native, &waiting).paced();

/// What makes the connections a run needs.
pub type Connect<'a> = &'a Connector<'a>;

/// The native connection to Lambda's runtime API at `base`, which bounds
/// no answer's time as a whole, as the runtime holds a request until an
/// invocation arrives, and gives one up that is sent nothing back for
/// longer than an invocation may run.
///
/// # Errors
///
/// When `base` may not be reached, or the client cannot be built.
pub fn waiting(base: &str, _: &Outbound) -> Result<Connection, String> {
    worded(herald_native::waiting(base).map(Connection::new))
}

/// The native connection to `base` within `outbound`: one reaching only its
/// origin, or, for [`Base::Public`], one reaching any public address
/// (ADR-0007).
///
/// # Errors
///
/// When `base` may not be reached, or the client cannot be built.
pub fn native(base: Base<'_>, outbound: &Outbound) -> Result<Connection, String> {
    match base {
        Base::At(url) => worded(herald_native::reaching([url], outbound).map(Connection::new)),
        Base::Among(urls) => worded(
            herald_native::reaching(urls.iter().map(String::as_str), outbound).map(Connection::new),
        ),
        Base::Public => worded(public_http(outbound).map(Connection::new)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_native_connections_wait_between_sendings_and_a_connector_waits_once_paced() {
        assert!(NATIVE.is_paced());
        let connector = Connector::new(&native, &waiting);
        assert!(!connector.is_paced());
        assert!(connector.paced().is_paced());
    }

    #[test]
    fn connections_hear_an_entry_not_kept_where_the_run_gave_what_hears_one() {
        let connector = Connector::new(&native, &waiting);
        assert!(connector.missed().is_none());
        let missed = Missed::default();
        missed.missed("the store is full".to_owned());
        let heard = connector.missing(missed).missed().unwrap();
        assert_eq!(heard.taken().as_deref(), Some("the store is full"));
    }
}
