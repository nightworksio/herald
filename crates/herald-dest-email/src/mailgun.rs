use herald_core::itself::USER_AGENT;
use herald_core::{Sent, Waits, status};
use herald_kinds::Probe;
use herald_ports::{Answered as _, Unread};
use lunarlight_http::{DynHttp, Method, Request, Response};
use lunarlight_mail::Message;
use lunarlight_mail::vendors::{Api, Extras, MAILGUN_API, MAILGUN_AU_API, MAILGUN_EU_API};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

use crate::answered::{refused, sent};

/// Mailgun, as herald names it.
pub(crate) const MAILGUN: &str = "Mailgun";

/// The base URL of Mailgun in each region a domain is made in, as its
/// region's value names it.
const REGIONS: [(&str, &str); 3] = [
    ("us", MAILGUN_API),
    ("eu", MAILGUN_EU_API),
    ("au", MAILGUN_AU_API),
];

/// The user Mailgun takes an API key as the password of
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/authentication>).
const USER: &str = "api";

/// Each region's value, as a key's error lists them: `"us", "eu" or
/// "au"`.
pub(crate) fn regions() -> String {
    let [rest @ .., (last, _)] = &REGIONS;
    let rest: Vec<String> = rest
        .iter()
        .map(|(region, _)| format!("\"{region}\""))
        .collect();
    format!("{} or \"{last}\"", rest.join(", "))
}

/// The base URL of Mailgun in `region`.
///
/// # Errors
///
/// Why `region` names none.
pub fn hosted(region: &str) -> Result<&'static str, String> {
    REGIONS
        .iter()
        .find(|(named, _)| *named == region)
        .map(|(_, url)| *url)
        .ok_or_else(|| {
            format!(
                "it is not a region {MAILGUN} makes domains in; give {}, where the domain was \
                 made",
                regions()
            )
        })
}

/// Mailgun, sending as one domain with one API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailgun {
    url: String,
    domain: String,
    key: Secret<String>,
    tls_required: bool,
}

impl Mailgun {
    /// Mailgun at the base URL `url`, sending as `domain` with the API key
    /// `key`.
    #[must_use]
    pub fn new(url: &str, domain: &str, key: Secret<String>) -> Self {
        Self {
            url: url.to_owned(),
            domain: domain.to_owned(),
            key,
            tls_required: false,
        }
    }

    /// It, sending each message with TLS required where `required`.
    #[must_use]
    pub fn requiring_tls(self, required: bool) -> Self {
        Self {
            tls_required: required,
            ..self
        }
    }

    /// The base URL its requests reach, and no other.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// `request` to `path` under its domain, carrying its key as HTTP Basic
    /// credentials.
    fn authorised(&self, method: Method, path: &str) -> Request {
        let url = format!("{}{path}", self.url);
        Request::new(method, SecretText::plain(url))
            .identified(USER_AGENT)
            .header(
                "Authorization",
                SecretText::plain("Basic ").and_secret(Secret::named_if(
                    self.key.name(),
                    herald_core::basic(USER, self.key.expose()),
                )),
            )
    }

    /// Its API, sending messages of at most `most` bytes with tracking off,
    /// and TLS required where it says so.
    fn api(&self, most: usize) -> Result<Api, lunarlight_mail::vendors::Error> {
        let api = Api::mailgun(&self.domain, &self.key)?
            .at(&self.url)?
            .identified(USER_AGENT)
            .most(most)
            .tracking(false);
        Ok(if self.tls_required {
            api.requiring_tls()
        } else {
            api
        })
    }

    /// Sends `message`, of at most `most` bytes, and reads the answer.
    ///
    /// # Errors
    ///
    /// When the request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (message, most): (&Message, usize),
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let written = self
            .api(most)
            .and_then(|api| Ok((api.request(message, &Extras::new())?, api)));
        let (request, api) = match written {
            Ok(written) => written,
            Err(error) => return Ok(refused(&error, waits)),
        };
        let answer = http.send_boxed(request).await?;
        Ok(sent(&api, &answer, waits))
    }

    /// What Mailgun says of its domain, asked with its key, sending
    /// nothing: whether it takes the key, and sends as the domain to
    /// anyone.
    pub async fn probe(&self, http: &dyn DynHttp) -> Vec<Probe> {
        let request = self.authorised(Method::Get, &format!("/v4/domains/{}", self.domain));
        match http.send_boxed(request).await {
            Ok(answer) => domain(&answer),
            Err(error) => vec![Probe::Credential(format!(
                "{MAILGUN} could not be asked: {error}"
            ))],
        }
    }
}

/// What a `GET /v4/domains/{name}` answer says
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/domains/get-v4-domains--name->).
/// A domain sending key may only send
/// (<https://documentation.mailgun.com/docs/mailgun/api-reference/authentication>),
/// so a key refused here may still send.
fn domain(answer: &Response) -> Vec<Probe> {
    if answer.refuses_credential() {
        return vec![Probe::Said(format!(
            "{MAILGUN} does not let its key read the domain, answering {}: a domain sending key \
             may only send, so whether this one sends is not asked; a key Mailgun does not take \
             is answered so too",
            answer.status
        ))];
    }
    if answer.status == status::NOT_FOUND {
        return vec![Probe::Credential(format!(
            "{MAILGUN} knows no such domain in its region, answering 404; check domain and region"
        ))];
    }
    if !answer.succeeded() {
        return vec![Probe::Credential(format!(
            "{MAILGUN} could not be asked, answering {}",
            answer.status
        ))];
    }
    let said = serde_json::from_slice::<Value>(answer.whole()).unwrap_or_default();
    let field = |name| said.get("domain").and_then(|domain| domain.get(name));
    let mut probes = vec![Probe::Taken];
    if field("is_disabled").and_then(Value::as_bool) == Some(true) {
        probes.push(Probe::Route {
            key: None,
            why: format!("{MAILGUN} has the domain disabled"),
        });
    }
    if field("type").and_then(Value::as_str) == Some("sandbox") {
        probes.push(Probe::Said(format!(
            "the domain is a {MAILGUN} sandbox domain: it sends only to the recipients the \
             account authorised (https://documentation.mailgun.com/docs/mailgun/user-manual/domains/domains-sandbox)"
        )));
    }
    probes
}

/// Whether `answer`, a client error, is Mailgun's own: a JSON object
/// carrying the `message` every refusal it documents carries.
pub(crate) fn declines(answer: &Response) -> bool {
    answer.is_json()
        && serde_json::from_slice::<Value>(answer.whole())
            .is_ok_and(|said| said.get("message").is_some_and(Value::is_string))
}
