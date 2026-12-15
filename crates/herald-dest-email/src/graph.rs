use std::sync::Arc;

use herald_core::itself::USER_AGENT;
use herald_core::{Declined, Facts, Sent, Waits};
use herald_kinds::Probe;
use herald_oauth::microsoft::{self, App, Cloud};
use herald_oauth::{Held, Service};
use herald_ports::{Answered as _, Answering as _, Asking as _, Unread};
use jiff::Timestamp;
use lunarlight_crypto::encode_base64;
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

use crate::email::repeatable;
use crate::message::Written;

/// Microsoft Graph, as herald names it.
pub(crate) const GRAPH: &str = "Microsoft Graph";

/// The most bytes of one message herald sends through Microsoft Graph
/// where `request_bytes` is unset: a file "under 3 MB" goes in a single
/// request, read as 3,000,000 bytes, the smaller reading
/// (<https://learn.microsoft.com/en-us/graph/outlook-large-attachments>).
pub const GRAPH_BYTES: usize = 3_000_000;

/// The most bytes `request_bytes` may give: an Exchange Online
/// administrator sets a message size limit "between 1 MB and 150 MB",
/// read as 150,000,000 bytes, the smaller reading
/// (<https://learn.microsoft.com/en-us/office365/servicedescriptions/exchange-online-service-description/exchange-online-limits>).
pub const GRAPH_MOST: usize = 150_000_000;

/// Microsoft's sign-in, its token named as the Microsoft Graph sender's.
const SERVICE: Service = Service {
    name: microsoft::SIGN_IN,
    token: "the Microsoft Graph sender's token",
    longest: microsoft::LIFETIME,
};

/// An app registered in a Microsoft cloud, signing in with its client
/// secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    /// The cloud it is registered in.
    pub cloud: Cloud,
    /// The tenant it signs in under.
    pub tenant: String,
    /// Its app registration's id.
    pub client_id: String,
    /// Its client secret.
    pub client_secret: Secret<String>,
}

/// Microsoft Graph, sending from one user's mailbox as one app, its token
/// held in memory alone.
#[derive(Debug, Clone)]
pub struct Graph {
    app: Registered,
    user: String,
    held: Arc<Held>,
    bases: Vec<String>,
}

impl PartialEq for Graph {
    fn eq(&self, other: &Self) -> bool {
        (&self.app, &self.user) == (&other.app, &other.user) && Arc::ptr_eq(&self.held, &other.held)
    }
}

impl Eq for Graph {}

impl Graph {
    /// Microsoft Graph, sending from `user`'s mailbox as `app`.
    #[must_use]
    pub fn new(app: Registered, user: &str) -> Self {
        let bases = [app.cloud.login(), app.cloud.graph()]
            .map(str::to_owned)
            .to_vec();
        Self {
            app,
            user: user.to_owned(),
            held: Arc::default(),
            bases,
        }
    }

    /// The base URLs its requests reach, and no other: its cloud's sign-in
    /// and its Microsoft Graph.
    #[must_use]
    pub fn bases(&self) -> &[String] {
        &self.bases
    }

    /// The client credentials sign-in for its cloud's Microsoft Graph.
    fn signing_in(&self) -> Result<Request, Declined> {
        App {
            login: self.app.cloud.login(),
            tenant: &self.app.tenant,
            client_id: &self.app.client_id,
            secret: &self.app.client_secret,
            resource: self.app.cloud.graph(),
        }
        .signing_in("app's tenant")
    }

    /// The request sending `written` from its user's mailbox with `token`:
    /// the message in base64, as `text/plain`
    /// (<https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http>).
    ///
    /// # Errors
    ///
    /// Where its user is no path segment.
    pub fn request(&self, written: &Written, token: Secret<String>) -> Result<Request, Declined> {
        let user = Declined::segment(&self.user, "sending mailbox")?;
        Ok(Request::new(
            Method::Post,
            SecretText::plain(format!(
                "{}/v1.0/users/{user}/sendMail",
                self.app.cloud.graph()
            )),
        )
        .identified(USER_AGENT)
        .header("Content-Type", SecretText::plain("text/plain"))
        .bearing(token)
        .body(encode_base64(written.message.as_bytes())))
    }

    /// Sends `written` at `now`, signing in first where it holds no token,
    /// and reads the answer: 202, with no body, where Microsoft Graph took
    /// it.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        written: &Written,
        now: Timestamp,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let token = match SERVICE
            .token(&self.held, (http, now, waits), || {
                std::future::ready(self.signing_in().map_err(|declined| declined.to_string()))
            })
            .await?
        {
            Ok(token) => token,
            Err(unsigned) => return Ok(Sent::Refused(SERVICE.unsigned(unsigned))),
        };
        let request = match self.request(written, token) {
            Ok(request) => request,
            Err(declined) => return Ok(Sent::Refused(declined.to_string())),
        };
        let answer = http.send_boxed(request).await?;
        Ok(answer
            .failure(waits, None, GRAPH, || said(&answer))
            .unwrap_or(Sent::Landed(Facts::default())))
    }

    /// Whether Microsoft's sign-in gives its app a token, sending nothing.
    pub async fn probe(&self, http: &dyn DynHttp) -> Probe {
        let request = match self.signing_in() {
            Ok(request) => request,
            Err(declined) => return Probe::Credential(declined.to_string()),
        };
        match http.answer(request).await {
            Ok(answer) => SERVICE
                .probed(answer)
                .map_or_else(Probe::Credential, |()| Probe::Taken),
            Err(error) => Probe::credential(microsoft::SIGN_IN, &Err(error)),
        }
    }
}

/// The code a Microsoft Graph error names, never its message, where it
/// names one herald repeats.
fn said(answer: &Response) -> String {
    code(answer)
        .filter(|code| repeatable(code))
        .unwrap_or_default()
}

/// The code a Microsoft Graph error envelope names
/// (<https://learn.microsoft.com/en-us/graph/errors>).
fn code(answer: &Response) -> Option<String> {
    serde_json::from_slice::<Value>(answer.whole())
        .ok()?
        .get("error")?
        .get("code")?
        .as_str()
        .map(str::to_owned)
}

/// Whether `answer`, a client error, is Microsoft Graph's own error
/// envelope.
pub(crate) fn declines(answer: &Response) -> bool {
    code(answer).is_some()
}
