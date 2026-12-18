use herald_core::itself::USER_AGENT;
use herald_core::{Facts, Sent, Waits};
use herald_kinds::Probe;
use herald_ports::{Answered as _, Asking as _, Unread};
use lunarlight_http::{DynHttp, IdempotencyKey, Method, Request, Response};
use lunarlight_mail::vendors::{Api, Extras};
use lunarlight_mail::{Message, MessageId};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

use crate::answered::{refused, sent};
use crate::email::repeatable;

/// Resend, as herald names it.
pub(crate) const RESEND: &str = "Resend";

/// What doctor says of a Resend destination (ADR-0094 decision 4).
pub const RESEND_NOTE: &str = "sends each message's parts, from which Resend writes the message, so the message sent is Resend's rather than herald's; each later part of an announcement replies to the first by the Message-ID Resend gave it, read back with one more request after the first is sent; Resend takes no tracking setting with a message: open and click tracking are its sending domain's settings, off unless turned on there";

/// The settings of a Resend domain that track its messages, as its
/// `GET /domains` answer names them and what each tracks
/// (<https://resend.com/docs/api-reference/domains/list-domains>).
const TRACKING: [(&str, &str); 2] = [("open_tracking", "opens"), ("click_tracking", "clicks")];

/// Resend, sending with one API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resend {
    url: String,
    key: Secret<String>,
}

impl Resend {
    /// Resend at the base URL `url`, sending with the API key `key`.
    #[must_use]
    pub fn new(url: &str, key: Secret<String>) -> Self {
        Self {
            url: url.to_owned(),
            key,
        }
    }

    /// The base URL its requests reach, and no other.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// A request to `path`, carrying its key.
    fn authorised(&self, method: Method, path: &str) -> Request {
        Request::new(method, SecretText::plain(format!("{}{path}", self.url)))
            .identified(USER_AGENT)
            .accepting("application/json")
            .bearing(self.key.clone())
    }

    /// Its API.
    fn api(&self) -> Result<Api, lunarlight_mail::vendors::Error> {
        Ok(Api::resend(self.key.clone())?
            .at(&self.url)?
            .identified(USER_AGENT))
    }

    /// Sends `message`'s parts, from which Resend writes the message, once
    /// for the idempotency key `key` where it is one a header carries, and
    /// reads the answer; where Resend took it, reads back the Message-ID
    /// Resend gave it, kept as the thread a later part replies to.
    ///
    /// # Errors
    ///
    /// When the request sending it got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (message, key): (&Message, &str),
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let extras = match IdempotencyKey::new(key) {
            Ok(key) => Extras::new().idempotent(&key),
            Err(_) => Extras::new(),
        };
        let written = self
            .api()
            .and_then(|api| Ok((api.request(message, &extras)?, api)));
        let (request, api) = match written {
            Ok(written) => written,
            Err(error) => return Ok(refused(&error, waits)),
        };
        let answer = http.send_boxed(request).await?;
        let facts = match sent(&api, &answer, waits) {
            Sent::Landed(facts) => facts,
            failed => return Ok(failed),
        };
        let thread = match &facts.message {
            Some(id) => self.message_id(http, id).await,
            None => None,
        };
        Ok(Sent::Landed(Facts { thread, ..facts }))
    }

    /// The Message-ID Resend gave the email of `id`, read back with
    /// `GET /emails/{id}`, where it answers one herald names a parent by
    /// (<https://resend.com/docs/api-reference/emails/retrieve-email>).
    async fn message_id(&self, http: &dyn DynHttp, id: &str) -> Option<String> {
        if !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return None;
        }
        let answer = http
            .send_boxed(self.authorised(Method::Get, &format!("/emails/{id}")))
            .await
            .ok()
            .filter(Response::succeeded)?;
        serde_json::from_slice::<Value>(answer.whole())
            .ok()?
            .get("message_id")?
            .as_str()
            .and_then(|message_id| MessageId::parse(message_id).ok())
            .map(|message_id| message_id.to_string())
    }

    /// What Resend says of its key, asked by listing its domains, sending
    /// nothing: whether it takes the key, a key that may only send being
    /// answered `restricted_api_key`
    /// (<https://resend.com/docs/api-reference/errors>); and where it
    /// lists `domain`, whether that domain tracks opens or clicks.
    pub async fn probe(&self, http: &dyn DynHttp, domain: &str) -> Vec<Probe> {
        match http
            .send_boxed(self.authorised(Method::Get, "/domains"))
            .await
        {
            Ok(answer) => domains(&answer, domain),
            Err(error) => vec![Probe::Credential(format!(
                "{RESEND} could not be asked: {error}"
            ))],
        }
    }
}

/// The name of the error a Resend answer carries, where herald repeats it.
fn named(answer: &Response) -> String {
    serde_json::from_slice::<Value>(answer.whole())
        .ok()
        .and_then(|said| said.get("name")?.as_str().map(str::to_owned))
        .filter(|name| repeatable(&name.replace('_', "")))
        .unwrap_or_default()
}

/// What a `GET /domains` answer says, and of `domain` where it lists it.
fn domains(answer: &Response, domain: &str) -> Vec<Probe> {
    if answer.refuses_credential() && named(answer) == "restricted_api_key" {
        return vec![Probe::Said(format!(
            "{RESEND} does not let its key list domains, answering {}: a key with sending access \
             alone may only send, so whether this one sends is not asked",
            answer.status
        ))];
    }
    if answer.refuses_credential() {
        return vec![Probe::Credential(format!(
            "{RESEND} does not take its API key, answering {}",
            answer.status
        ))];
    }
    if !answer.succeeded() {
        return vec![Probe::Credential(format!(
            "{RESEND} could not be asked, answering {}",
            answer.status
        ))];
    }
    let said = serde_json::from_slice::<Value>(answer.whole()).unwrap_or_default();
    let listed = said
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|listed| {
            listed
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| name.eq_ignore_ascii_case(domain))
        });
    let tracked: Vec<&str> = TRACKING
        .into_iter()
        .filter(|(setting, _)| {
            listed.is_some_and(|listed| listed.get(setting) == Some(&Value::Bool(true)))
        })
        .map(|(_, tracks)| tracks)
        .collect();
    let mut probes = vec![Probe::Taken];
    if !tracked.is_empty() {
        probes.push(Probe::Said(format!(
            "{RESEND} tracks the {} of every message sent from {domain}, a setting of the domain that no message can turn off; turn it off in the domain's settings at {RESEND}",
            tracked.join(" and ")
        )));
    }
    probes
}

/// Whether `answer`, a client error, is Resend's own: a JSON object
/// carrying the error's `name`.
pub(crate) fn declines(answer: &Response) -> bool {
    answer.is_json()
        && serde_json::from_slice::<Value>(answer.whole())
            .is_ok_and(|said| said.get("name").is_some_and(Value::is_string))
}
