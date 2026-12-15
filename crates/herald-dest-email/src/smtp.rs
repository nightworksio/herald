mod config;
mod dialogue;

use std::sync::Arc;

use herald_core::{Sent, Waits};
use herald_kinds::Probe;
use herald_oauth::microsoft::{self, App};
use herald_oauth::{Held, Service, google};
use herald_ports::{Opening, Unread};
use jiff::Timestamp;
use lunarlight_crypto::DynSigner;
use lunarlight_http::{DynHttp, HttpError, Request, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer as _, DynDialer, DynStream, Stream as _};

pub use dialogue::{
    Act, Auth, Errand, Garbled, INJECTED, LINE_MOST, REPLY_LINES, REPLY_MOST, Replies, Reply, SMTP,
    STRIPPED, Session, stuffed,
};

use crate::gmail::Grant;
use crate::graph::{GRAPH_MOST, Registered};
use crate::message::{Position, Written};

pub use config::{SEND_AS_APP_NOTE, USERNAME_MOST};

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

/// The most bytes one read of a server's replies takes.
const READ: usize = 8_192;

/// The scope Google gives a token for to sign in to its SMTP server by
/// XOAUTH2 (<https://developers.google.com/workspace/gmail/imap/xoauth2-protocol>).
pub const MAIL_SCOPE: &str = "https://mail.google.com/";

/// The resource a Microsoft app's token for SMTP is asked for, its scope
/// this and `/.default`, in Microsoft's public cloud
/// (<https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth>,
/// "Use client credentials grant flow").
pub const EXCHANGE: &str = "https://outlook.office365.com";

/// The port each way of securing a session takes where `port` is unset:
/// 465 for TLS from the first byte, 587 for submission upgraded in place
/// (RFC 8314 §3.3, RFC 6409 §3.1), and 25 for a plain session.
#[must_use]
pub const fn port(opening: Opening) -> u16 {
    match opening {
        Opening::Tls => 465,
        Opening::StartTls => 587,
        Opening::Plain => 25,
    }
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
    /// With a password, by this mechanism.
    Password(Auth),
    /// By XOAUTH2 as `username`, with a token `oauth` gives.
    Oauth {
        /// The user name.
        username: String,
        /// Where its token comes from.
        oauth: Oauth,
    },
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
            Login::Password(_) => Vec::new(),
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
            Login::Password(auth) => return Ok(Ok(auth.clone())),
            Login::Oauth { username, oauth } => (username, oauth),
        };
        let service = oauth.service();
        Ok(service
            .token(&self.held, (http, now, waits), || {
                oauth.signing_in(signer, now)
            })
            .await?
            .map(|token| Auth::Xoauth2 {
                username: username.clone(),
                token,
            })
            .map_err(|unsigned| service.unsigned(unsigned)))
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
        self.converse(streams, &auth, Errand::Send(written, places), waits)
            .await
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
        match self
            .converse(streams, &auth, Errand::Probe, Waits::DEFAULT)
            .await
        {
            Ok(Sent::Landed(_)) => Probe::Taken,
            Ok(Sent::Refused(why)) => Probe::Credential(why),
            Ok(Sent::RetryAfter(wait)) => {
                Probe::Credential(format!("{SMTP} asked herald to wait {wait:#}"))
            }
            Err(error) => Probe::Credential(format!("{SMTP} could not be reached: {error}")),
        }
    }

    /// One session with the server through `streams`, for `errand`.
    async fn converse(
        &self,
        streams: &dyn DynDialer,
        auth: &Auth,
        errand: Errand<'_>,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let dial = self.dial()?;
        let place = dial.place();
        let mut stream = streams.dial(dial).await?;
        let starttls = self.opening == Opening::StartTls;
        let mut session = Session::new(&self.hello, starttls, auth, errand, waits);
        let mut replies = Replies::default();
        let mut reply = match read((&mut *stream, &place), &mut replies).await? {
            Ok(reply) => Some(reply),
            Err(garbled) => return Ok(Sent::Refused(garbled.why().to_owned())),
        };
        loop {
            let said = match session.next(reply.as_ref()) {
                Act::Say(line) => line,
                Act::Data(message) => SecretText::plain(message),
                Act::Upgrade => {
                    if replies.pending() {
                        return Ok(Sent::Refused(INJECTED.to_owned()));
                    }
                    stream.start_tls().await?;
                    reply = None;
                    continue;
                }
                Act::Quit(sent) => {
                    drop(stream.write(SecretText::plain("QUIT\r\n")).await);
                    drop(read((&mut *stream, &place), &mut replies).await);
                    return Ok(sent);
                }
            };
            stream.write(said).await?;
            reply = match read((&mut *stream, &place), &mut replies).await? {
                Ok(reply) => Some(reply),
                Err(garbled) => return Ok(Sent::Refused(garbled.why().to_owned())),
            };
        }
    }
}

/// The next whole reply `stream` sends, read through `replies`.
///
/// # Errors
///
/// When the connection broke or closed before a whole reply.
async fn read(
    (stream, place): (&mut dyn DynStream, &SecretText),
    replies: &mut Replies,
) -> Result<Result<Reply, Garbled>, HttpError> {
    let mut buffer = vec![0; READ];
    loop {
        match replies.reply() {
            Ok(Some(reply)) => return Ok(Ok(reply)),
            Ok(None) => {}
            Err(garbled) => return Ok(Err(garbled)),
        }
        let read = stream.read(&mut buffer).await?;
        let Some(bytes) = buffer.get(..read).filter(|bytes| !bytes.is_empty()) else {
            return Err(HttpError::new(
                UnansweredKind::Broken,
                place,
                format!("{SMTP} closed the connection before its reply"),
            ));
        };
        replies.take(bytes);
    }
}
