use herald_core::itself::USER_AGENT;
use herald_core::{Sent, Waits};
use herald_kinds::Probe;
use herald_ports::{Answered as _, Unread};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Value, json};

use crate::email::landed;
use crate::parts::Parts;

/// Postmark, as herald names it.
pub(crate) const POSTMARK: &str = "Postmark";

/// Postmark's API (<https://postmarkapp.com/developer/api/email-api>).
pub const POSTMARK_URL: &str = "https://api.postmarkapp.com";

/// The most bytes of a request Postmark's Email API takes: 10 MB, read as
/// 10,000,000 bytes, the smaller reading
/// (<https://postmarkapp.com/developer/api/overview>, the 413 answer).
pub const POSTMARK_BYTES: usize = 10_000_000;

/// The most recipients of one message Postmark takes, across `To`, `Cc`
/// and `Bcc` (<https://postmarkapp.com/developer/api/email-api>).
pub const POSTMARK_RECIPIENTS: usize = 50;

/// The header Postmark takes a server token in (same page).
const TOKEN: &str = "X-Postmark-Server-Token";

/// The value of `TrackLinks` that tracks no link (same page).
const UNTRACKED_LINKS: &str = "None";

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
        herald_ports::request(method, SecretText::plain(format!("{}{path}", self.url)))
            .identified(USER_AGENT)
            .accepting("application/json")
            .header(TOKEN, SecretText::secret(self.token.clone()))
    }

    /// The `POST /email` request carrying `parts`, tracking off.
    #[must_use]
    pub fn request(&self, parts: &Parts) -> Request {
        let mut body = json!({
            "From": parts.from,
            "To": parts.to.join(", "),
            "Subject": parts.subject,
            "TextBody": parts.text,
            "Headers": parts
                .headers
                .iter()
                .map(|(name, value)| json!({ "Name": name, "Value": value }))
                .collect::<Vec<_>>(),
            "TrackOpens": false,
            "TrackLinks": UNTRACKED_LINKS,
        });
        let fields = [
            ("Cc", (!parts.cc.is_empty()).then(|| parts.cc.join(", "))),
            ("Bcc", (!parts.bcc.is_empty()).then(|| parts.bcc.join(", "))),
            ("ReplyTo", parts.reply_to.clone()),
            ("HtmlBody", parts.html.clone()),
            ("MessageStream", self.stream.clone()),
        ];
        for (name, value) in fields {
            if let (Some(value), Some(fields)) = (value, body.as_object_mut()) {
                fields.insert(name.to_owned(), Value::String(value));
            }
        }
        self.authorised(Method::Post, "/email")
            .header("Content-Type", SecretText::plain("application/json"))
            .body(body.to_string())
    }

    /// Sends `parts`, and reads the answer.
    ///
    /// # Errors
    ///
    /// When the request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        parts: &Parts,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let answer = http.send_boxed(self.request(parts)).await?;
        Ok(answer
            .failure(waits, None, POSTMARK, || code(&answer))
            .unwrap_or_else(|| landed(&answer, "MessageID")))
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

/// The error code a Postmark answer names, as it repeats it; none where it
/// names no number (<https://postmarkapp.com/developer/api/overview>).
fn code(answer: &Response) -> String {
    serde_json::from_slice::<Value>(answer.whole())
        .ok()
        .and_then(|said| said.get("ErrorCode")?.as_u64())
        .map(|code| format!("error code {code}"))
        .unwrap_or_default()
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
