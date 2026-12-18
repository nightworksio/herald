use herald_core::itself::USER_AGENT;
use herald_core::{Sent, Waits};
use herald_kinds::Probe;
use herald_ports::{Answered as _, Unread};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_mail::Message;
use lunarlight_mail::vendors::{Api, Extras};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

use crate::answered::{refused, sent};

/// Postmark, as herald names it.
pub(crate) const POSTMARK: &str = "Postmark";

/// The header Postmark takes a server token in
/// (<https://postmarkapp.com/developer/api/email-api>).
const TOKEN: &str = "X-Postmark-Server-Token";

/// What doctor says of a Postmark destination (ADR-0094 decision 4).
pub const POSTMARK_NOTE: &str = "sends each message's parts, from which Postmark writes the message, so the message sent is Postmark's rather than herald's; Postmark threads no message, so each later part of an announcement is a message of its own; each is sent with open and link tracking off";

/// Postmark, sending through one server with its server token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Postmark {
    url: String,
    token: Secret<String>,
    stream: Option<String>,
}

impl Postmark {
    /// Postmark at the base URL `url`, sending with the server token
    /// `token` through its default stream.
    #[must_use]
    pub fn new(url: &str, token: Secret<String>) -> Self {
        Self {
            url: url.to_owned(),
            token,
            stream: None,
        }
    }

    /// It, sending through the message stream `stream` where one is named.
    #[must_use]
    pub fn streaming(self, stream: Option<String>) -> Self {
        Self { stream, ..self }
    }

    /// The base URL its requests reach, and no other.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A request to `path`, carrying its token.
    fn authorised(&self, method: Method, path: &str) -> Request {
        Request::new(method, SecretText::plain(format!("{}{path}", self.url)))
            .identified(USER_AGENT)
            .accepting("application/json")
            .header(TOKEN, SecretText::secret(self.token.clone()))
    }

    /// Its API, tracking off, through its stream where it names one.
    fn api(&self) -> Result<Api, lunarlight_mail::vendors::Error> {
        let api = Api::postmark(self.token.clone())?
            .at(&self.url)?
            .identified(USER_AGENT)
            .tracking(false);
        Ok(match &self.stream {
            Some(stream) => api.stream(stream),
            None => api,
        })
    }

    /// Sends `message`'s parts, from which Postmark writes the message, and
    /// reads the answer.
    ///
    /// # Errors
    ///
    /// When the request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        message: &Message,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let written = self
            .api()
            .and_then(|api| Ok((api.request(message, &Extras::new())?, api)));
        let (request, api) = match written {
            Ok(written) => written,
            Err(error) => return Ok(refused(&error, waits)),
        };
        let answer = http.send_boxed(request).await?;
        Ok(sent(&api, &answer, waits))
    }

    /// What Postmark says of its server, asked with its token, sending
    /// nothing: whether it takes the token, and whether the server
    /// delivers or is a sandbox. Nothing else its answer holds is read.
    pub async fn probe(&self, http: &dyn DynHttp) -> Vec<Probe> {
        match http
            .send_boxed(self.authorised(Method::Get, "/server"))
            .await
        {
            Ok(answer) => server(&answer),
            Err(error) => vec![Probe::Credential(format!(
                "{POSTMARK} could not be asked: {error}"
            ))],
        }
    }
}

/// What a `GET /server` answer says
/// (<https://postmarkapp.com/developer/api/server-api>).
fn server(answer: &Response) -> Vec<Probe> {
    if answer.refuses_credential() {
        return vec![Probe::Credential(format!(
            "{POSTMARK} does not take its server token, answering {}",
            answer.status
        ))];
    }
    if !answer.succeeded() {
        return vec![Probe::Credential(format!(
            "{POSTMARK} could not be asked, answering {}",
            answer.status
        ))];
    }
    let said = serde_json::from_slice::<Value>(answer.whole()).unwrap_or_default();
    let mut probes = vec![Probe::Taken];
    if said.get("DeliveryType").and_then(Value::as_str) == Some("Sandbox") {
        probes.push(Probe::Route {
            key: None,
            why: format!("the {POSTMARK} server is a sandbox, which delivers no message"),
        });
    }
    probes
}

/// Whether `answer`, a client error, is Postmark's own: a JSON object
/// carrying the numeric `ErrorCode` every refusal it documents carries.
pub(crate) fn declines(answer: &Response) -> bool {
    answer.is_json()
        && serde_json::from_slice::<Value>(answer.whole())
            .is_ok_and(|said| said.get("ErrorCode").is_some_and(Value::is_u64))
}
