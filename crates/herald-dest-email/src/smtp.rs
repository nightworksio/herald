mod config;
mod refused;

use std::sync::Arc;

use herald_core::{Facts, Sent, Waits};
use herald_kinds::Probe;
use herald_oauth::microsoft::{self, App};
use herald_oauth::{Held, Service, google};
use herald_ports::{Opening, Unread};
use jiff::Timestamp;
use lunarlight_crypto::DynSigner;
use lunarlight_http::{DynHttp, HttpError, Request, UnansweredKind};
use lunarlight_mail::{Auth, Dialogue, Error, MOST_READ, Mechanism, QUIT, Replies, Step, Written};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{Dial, Dialer as _, DynDialer, DynStream, Stream as _};

pub use config::{SEND_AS_APP_NOTE, USERNAME_MOST};
pub use refused::{INJECTED, LONGER, SMTP, STRIPPED, UNREADABLE};

use crate::gmail::Grant;
use crate::graph::{GRAPH_MOST, Registered};
use crate::message::Position;

/// An SMTP server, as a fault of its keys names the transport.
pub(crate) const SMTP_PROVIDER: &str = "SMTP";

/// Where SMTPUTF8 is defined, which a server offers in its `EHLO` answer
/// where it takes addresses beyond ASCII; herald asks for it before
/// `MAIL FROM`, and refuses a server that does not offer it.
pub const SMTPUTF8: &str = "https://www.rfc-editor.org/rfc/rfc6531.html";

/// The most bytes of a message herald writes for an SMTP server, which
/// names its own bound in its `EHLO` answer's `SIZE` (RFC 1870): as many as
/// Exchange Online lets an administrator allow, the largest bound of a
/// service herald sends through.
pub const SMTP_BYTES: usize = GRAPH_MOST;

/// The scope Google gives a token for to sign in to its SMTP server by
/// XOAUTH2 (<https://developers.google.com/workspace/gmail/imap/xoauth2-protocol>).
pub const MAIL_SCOPE: &str = "https://mail.google.com/";

/// The resource a Microsoft app's token for SMTP is asked for, its scope
/// this and `/.default`, in Microsoft's public cloud
/// (<https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth>,
/// "Use client credentials grant flow").
pub const EXCHANGE: &str = "https://outlook.office365.com";

/// How a session opened as `opening` is secured.
const fn opened(opening: Opening) -> lunarlight_mail::Opening {
    match opening {
        Opening::Tls => lunarlight_mail::Opening::Tls,
        Opening::StartTls => lunarlight_mail::Opening::StartTls,
        Opening::Plain => lunarlight_mail::Opening::Plain,
    }
}

/// The port each way of securing a session takes where `port` is unset:
/// 465 for TLS from the first byte, 587 for submission upgraded in place
/// (RFC 8314 §3.3, RFC 6409 §3.1), and 25 for a plain session.
#[must_use]
pub const fn port(opening: Opening) -> u16 {
    opened(opening).port()
}

/// How an SMTP destination gets the token it signs in with by XOAUTH2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Oauth {
    /// A Microsoft app's client credentials, for `resource`.
    Microsoft {
        /// The app.
        app: Registered,
        /// The resource its token is for.
        resource: String,
    },
    /// A Google grant.
    Google(Grant),
}

impl Oauth {
    /// Its sign-in service, its token named as the SMTP sender's.
    const fn service(&self) -> Service {
        match self {
            Self::Microsoft { .. } => Service {
                name: microsoft::SIGN_IN,
                token: "the SMTP sender's token",
                longest: microsoft::LIFETIME,
            },
            Self::Google(_) => Service {
                name: google::SIGN_IN,
                token: "the SMTP sender's token",
                longest: google::LIFETIME,
            },
        }
    }

    /// The base URL of its sign-in.
    fn base(&self) -> String {
        match self {
            Self::Microsoft { app, .. } => app.cloud.login().to_owned(),
            Self::Google(_) => google::TOKEN_URL.to_owned(),
        }
    }

    /// The sign-in it makes at `now`, signed through `signer` where it is a
    /// service account's.
    async fn signing_in(&self, signer: &dyn DynSigner, now: Timestamp) -> Result<Request, String> {
        match self {
            Self::Microsoft { app, resource } => App {
                login: app.cloud.login(),
                tenant: &app.tenant,
                client_id: &app.client_id,
                secret: &app.client_secret,
                resource,
            }
            .signing_in("app's tenant")
            .map_err(|declined| declined.to_string()),
            Self::Google(grant) => grant.signing_in(MAIL_SCOPE, signer, now).await,
        }
    }
}

/// How an SMTP destination signs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// As `username` with a password, by `mechanism`.
    Password {
        /// The mechanism, `PLAIN` or `LOGIN`.
        mechanism: Mechanism,
        /// The user name.
        username: String,
        /// The password.
        password: Secret<String>,
    },
    /// By XOAUTH2 as `username`, with a token `oauth` gives.
    Oauth {
        /// The user name.
        username: String,
        /// Where its token comes from.
        oauth: Oauth,
    },
}

/// The way `username` signs in by `mechanism` with `credential`; why it
/// cannot, as a refusal says it, otherwise.
fn signing(
    mechanism: Mechanism,
    username: &str,
    credential: Secret<String>,
) -> Result<Auth, String> {
    let auth = match mechanism {
        Mechanism::Plain => Auth::plain(username, credential),
        Mechanism::Login => Auth::login(username, credential),
        _ => Auth::xoauth2(username, credential),
    };
    auth.map_err(|refused| refused.to_string())
}

/// An SMTP server, reached at its host and port, secured as it opens or in
/// place, greeted by a name and signed in to; a token it signs in with
/// held in memory alone.
#[derive(Debug, Clone)]
pub struct Smtp {
    host: String,
    port: u16,
    opening: Opening,
    hello: String,
    login: Login,
    held: Arc<Held>,
    bases: Vec<String>,
}

impl PartialEq for Smtp {
    fn eq(&self, other: &Self) -> bool {
        (
            &self.host,
            self.port,
            self.opening,
            &self.hello,
            &self.login,
        ) == (
            &other.host,
            other.port,
            other.opening,
            &other.hello,
            &other.login,
        ) && Arc::ptr_eq(&self.held, &other.held)
    }
}

impl Eq for Smtp {}

impl Smtp {
    /// The server at `host` and `port`, secured as `opening` says, greeted
    /// as `hello` and signed in to as `login` says.
    #[must_use]
    pub fn new(host: &str, port: u16, opening: Opening, hello: &str, login: Login) -> Self {
        let bases = match &login {
            Login::Password { .. } => Vec::new(),
            Login::Oauth { oauth, .. } => vec![oauth.base()],
        };
        Self {
            host: host.to_owned(),
            port,
            opening,
            hello: hello.to_owned(),
            login,
            held: Arc::default(),
            bases,
        }
    }

    /// The host and port it connects to, and no other, and how each
    /// connection opens, where a connection can be made to its host.
    #[must_use]
    pub fn to(&self) -> Option<Dial> {
        self.dial().ok()
    }

    /// Where its connections go and how each opens.
    ///
    /// # Errors
    ///
    /// Where its host is neither a host name nor an address, which no
    /// connection is made to.
    fn dial(&self) -> Result<Dial, HttpError> {
        self.opening
            .dial(&self.host, self.port)
            .map_err(|undialled| {
                let place = SecretText::plain(format!("{}:{}", self.host, self.port));
                HttpError::new(UnansweredKind::Unconnected, &place, undialled)
            })
    }

    /// The base URLs its `Http` reaches, and no other: the sign-in of the
    /// token it signs in with, where it signs in with one.
    #[must_use]
    pub fn bases(&self) -> &[String] {
        &self.bases
    }

    /// The way it signs in at `now`, a token asked for through `http` and
    /// signed through `signer` where it signs in by one; why there is none
    /// otherwise, as a refusal says it.
    async fn auth(
        &self,
        http: &dyn DynHttp,
        (signer, now): (&dyn DynSigner, Timestamp),
        waits: Waits,
    ) -> Result<Result<Auth, String>, Unread> {
        let (username, oauth) = match &self.login {
            Login::Password {
                mechanism,
                username,
                password,
            } => return Ok(signing(*mechanism, username, password.clone())),
            Login::Oauth { username, oauth } => (username, oauth),
        };
        let service = oauth.service();
        Ok(
            match service
                .token(&self.held, (http, now, waits), || {
                    oauth.signing_in(signer, now)
                })
                .await?
            {
                Ok(token) => signing(Mechanism::Xoauth2, username, token),
                Err(unsigned) => Err(service.unsigned(unsigned)),
            },
        )
    }

    /// `dialogue`, signing in as `auth` says, over a plain connection where
    /// its session opens plain, which is to a loopback host alone.
    fn signed(&self, dialogue: Dialogue, auth: Auth) -> Dialogue {
        let dialogue = dialogue.signing_in(auth);
        if self.opening == Opening::Plain {
            dialogue.cleartext_allowed()
        } else {
            dialogue
        }
    }

    /// Sends `written`, its recipients at `places`, in one session through
    /// `streams`, signing in as it does at `now`, and reads each reply.
    ///
    /// # Errors
    ///
    /// When a connection could not be made, or broke.
    pub async fn send(
        &self,
        (http, streams): (&dyn DynHttp, &dyn DynDialer),
        (written, places): (&Written, &[Position]),
        signing: (&dyn DynSigner, Timestamp),
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let auth = match self.auth(http, signing, waits).await? {
            Ok(auth) => auth,
            Err(why) => return Ok(Sent::Refused(why)),
        };
        let mechanism = auth.mechanism();
        let envelope = written.envelope().clone();
        let dialogue =
            match Dialogue::sending(&self.hello, opened(self.opening), envelope, written.text()) {
                Ok(dialogue) => self.signed(dialogue, auth),
                Err(error) => {
                    return Ok(Sent::Refused(refused::refused(&error, mechanism, places)));
                }
            };
        let outcome = self.converse(streams, dialogue).await?;
        Ok(match outcome {
            Ok(()) => Sent::Landed(Facts::default()),
            Err(error) if error.transient() => Sent::RetryAfter(waits.outage),
            Err(error) => Sent::Refused(refused::refused(&error, mechanism, places)),
        })
    }

    /// Whether the server takes herald's sign-in, asked at `now` through
    /// `streams`: it connects, secures the session, greets the server,
    /// signs in and says `QUIT` before any `MAIL FROM`, sending nothing.
    pub async fn probe(
        &self,
        (http, streams): (&dyn DynHttp, &dyn DynDialer),
        signing: (&dyn DynSigner, Timestamp),
    ) -> Probe {
        let auth = match self.auth(http, signing, Waits::DEFAULT).await {
            Ok(Ok(auth)) => auth,
            Ok(Err(why)) => return Probe::Credential(why),
            Err(error) => return Probe::Credential(error.to_string()),
        };
        let mechanism = auth.mechanism();
        let dialogue = match Dialogue::probing(&self.hello, opened(self.opening)) {
            Ok(dialogue) => self.signed(dialogue, auth),
            Err(error) => return Probe::Credential(refused::refused(&error, mechanism, &[])),
        };
        match self.converse(streams, dialogue).await {
            Ok(Ok(())) => Probe::Taken,
            Ok(Err(error)) if error.transient() => Probe::Credential(format!(
                "{SMTP} asked herald to wait {:#}",
                Waits::DEFAULT.outage
            )),
            Ok(Err(error)) => Probe::Credential(refused::refused(&error, mechanism, &[])),
            Err(error) => Probe::Credential(format!("{SMTP} could not be reached: {error}")),
        }
    }

    /// One session with the server through `streams`, carrying `dialogue`
    /// to its end: what the server did of what it was asked, or why not.
    ///
    /// # Errors
    ///
    /// When a connection could not be made, or broke.
    async fn converse(
        &self,
        streams: &dyn DynDialer,
        mut dialogue: Dialogue,
    ) -> Result<Result<(), Error>, Unread> {
        let dial = self.dial()?;
        let place = dial.place();
        let mut stream = streams.dial(dial).await?;
        let mut step = heard((&mut *stream, &place), &mut dialogue).await?;
        loop {
            step = match step {
                Ok(Step::Send(said)) => {
                    stream.write(said).await?;
                    heard((&mut *stream, &place), &mut dialogue).await?
                }
                Ok(Step::StartTls) => {
                    stream.start_tls().await?;
                    dialogue.secured()
                }
                Ok(Step::Quit(outcome)) => {
                    quit(&mut *stream).await;
                    return Ok(outcome.map(drop));
                }
                Ok(_) => heard((&mut *stream, &place), &mut dialogue).await?,
                Err(error) => return Ok(Err(error)),
            };
        }
    }
}

/// What `dialogue` asks for once `stream` sent it a whole reply.
///
/// # Errors
///
/// When the connection broke or closed before a whole reply.
async fn heard(
    (stream, place): (&mut dyn DynStream, &SecretText),
    dialogue: &mut Dialogue,
) -> Result<Result<Step, Error>, HttpError> {
    let mut buffer = vec![0; MOST_READ];
    loop {
        let read = stream.read(&mut buffer).await?;
        let Some(bytes) = buffer.get(..read).filter(|bytes| !bytes.is_empty()) else {
            return Err(HttpError::new(
                UnansweredKind::Broken,
                place,
                format!("{SMTP} closed the connection before its reply"),
            ));
        };
        match dialogue.receive(bytes) {
            Ok(Step::Receive) => {}
            asked => return Ok(asked),
        }
    }
}

/// `QUIT` said on `stream`, and its reply read, whatever it is: the
/// outcome is known, and nothing the server says now changes it.
async fn quit(stream: &mut dyn DynStream) {
    if stream.write(SecretText::plain(QUIT)).await.is_err() {
        return;
    }
    let mut replies = Replies::default();
    let mut buffer = vec![0; MOST_READ];
    while let Ok(read @ 1..) = stream.read(&mut buffer).await {
        replies.take(buffer.get(..read).unwrap_or_default());
        if !matches!(replies.reply(), Ok(None)) {
            break;
        }
    }
}
