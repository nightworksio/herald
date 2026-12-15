use std::collections::BTreeMap;
use std::sync::Mutex;

use herald_core::itself::unversioned;
use herald_ports::{Answered as _, Asking as _};
use lunarlight_http::{Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_secret::{SecretText, Segment};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::audit::{credentials, secret_header};
use crate::lock;
use crate::scrub::Scrub;

/// A request as a fixture holds it: its secrets redacted, herald's version in
/// its `User-Agent` shown as `«version»`, a JSON body as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recorded {
    /// The method.
    pub method: String,
    /// The URL, its secrets redacted.
    pub url: String,
    /// The headers, their secrets redacted.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The body: JSON where it parses as JSON, otherwise its text; a
    /// sealed body by its length alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

impl Recorded {
    /// `request` as a fixture holds it.
    #[must_use]
    pub fn of(request: &Request) -> Self {
        Self {
            method: request.method.as_str().to_owned(),
            url: request.url.redacted(),
            headers: request
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), shown_header(name, value)))
                .collect(),
            body: match request.shown_body() {
                Some(shown) if request.sealed => Some(Value::String(shown)),
                _ => body(&request.body),
            },
        }
    }
}

fn shown_header(name: &str, value: &SecretText) -> String {
    if name.eq_ignore_ascii_case("User-Agent") {
        unversioned(&value.redacted())
    } else {
        value.redacted()
    }
}

/// A response as a fixture holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The status code.
    pub status: u16,
    /// The headers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The body: JSON where it parses as JSON, otherwise its text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

impl Answer {
    fn of(response: &Response) -> Self {
        Self {
            status: response.status,
            headers: response
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), value.expose().to_string()))
                .collect(),
            body: body(response.whole()),
        }
    }

    fn response(&self) -> Response {
        let body = match &self.body {
            None => Vec::new(),
            Some(Value::String(text)) => text.clone().into_bytes(),
            Some(json) => json.to_string().into_bytes(),
        };
        Response::new(self.status, Headers::received(self.headers.clone()), body)
    }
}

/// One request and the response it got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    /// The request.
    pub request: Recorded,
    /// The response.
    pub response: Answer,
}

/// The exchanges of one recorded conversation, in order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Fixture {
    /// The exchanges.
    pub exchanges: Vec<Exchange>,
}

impl Fixture {
    /// The fixture `json` holds.
    ///
    /// # Errors
    ///
    /// When `json` is not a fixture.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let fixture: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        fixture.audit(&[])?;
        Ok(fixture)
    }

    /// Whether the fixture holds no credential: none of `secrets`, nothing
    /// shaped like a token, and no header that only carries credentials
    /// without its secret redacted.
    ///
    /// # Errors
    ///
    /// Each credential found, by where it is and what it looks like, never
    /// by its value.
    pub fn audit(&self, secrets: &[String]) -> Result<(), String> {
        let texts = self.texts();
        let mut found = handed(&texts, secrets);
        for (index, (exchange, text)) in self.exchanges.iter().zip(&texts).enumerate() {
            found.extend(
                credentials(text)
                    .into_iter()
                    .map(|what| format!("exchange {index} holds {what}")),
            );
            let headers = exchange
                .request
                .headers
                .iter()
                .chain(&exchange.response.headers);
            found.extend(
                headers
                    .filter(|(name, value)| secret_header(name, value))
                    .map(|(name, _)| format!("exchange {index} has a {name} header in the clear")),
            );
        }
        verdict(&found)
    }

    fn texts(&self) -> Vec<String> {
        self.exchanges
            .iter()
            .map(|exchange| serde_json::json!(exchange).to_string())
            .collect()
    }

    /// The fixture as pretty JSON, ending in a newline.
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{}\n",
            serde_json::to_string_pretty(&self.exchanges_value()).unwrap_or_default()
        )
    }

    fn exchanges_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

fn handed(texts: &[String], secrets: &[String]) -> Vec<String> {
    texts
        .iter()
        .enumerate()
        .filter(|(_, text)| {
            secrets
                .iter()
                .any(|secret| !secret.is_empty() && text.contains(secret.as_str()))
        })
        .map(|(index, _)| format!("exchange {index} holds a secret it was handed"))
        .collect()
}

fn verdict(found: &[String]) -> Result<(), String> {
    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("\n"))
    }
}

fn body(bytes: &[u8]) -> Option<Value> {
    if bytes.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    Some(serde_json::from_str(&text).unwrap_or_else(|_| Value::String(text.into_owned())))
}

fn secrets(request: &Request) -> Vec<String> {
    let texts = std::iter::once(&request.url).chain(request.headers.iter().map(|(_, value)| value));
    texts
        .flat_map(lunarlight_secret::SecretText::segments)
        .filter_map(|segment| match segment {
            Segment::Secret(secret) => Some(secret.expose().to_owned()),
            Segment::Plain(_) => None,
        })
        .collect()
}

/// An `Http` that answers from a fixture, in order, and refuses any request
/// the fixture does not hold next.
#[derive(Debug)]
pub struct Replay {
    fixture: Fixture,
    state: Mutex<(usize, Vec<String>)>,
}

impl Replay {
    /// A replay of `fixture`.
    #[must_use]
    pub fn of(fixture: Fixture) -> Self {
        Self {
            fixture,
            state: Mutex::new((0, Vec::new())),
        }
    }

    /// Whether every exchange was asked for, in order, and nothing else was.
    ///
    /// # Errors
    ///
    /// Each request the fixture did not hold, and each exchange never asked for.
    pub fn finish(&self) -> Result<(), String> {
        let (next, misses) = lock(&self.state).clone();
        let unasked: Vec<String> = self
            .fixture
            .exchanges
            .iter()
            .skip(next)
            .map(|exchange| {
                format!(
                    "never asked: {} {}",
                    exchange.request.method, exchange.request.url
                )
            })
            .collect();
        let problems: Vec<String> = misses.into_iter().chain(unasked).collect();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }
}

/// Why a replay refuses a request its fixture does not expect next.
const UNRECORDED: &str = "the fixture expects another request next";

impl Http for Replay {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let recorded = Recorded::of(&request);
        let mut state = lock(&self.state);
        let expected = self.fixture.exchanges.get(state.0);
        match expected {
            Some(exchange) if exchange.request == recorded => {
                state.0 += 1;
                Ok(exchange.response.response())
            }
            _ => {
                let wanted = expected.map_or_else(
                    || "nothing".to_owned(),
                    |exchange| serde_json::to_string(&exchange.request).unwrap_or_default(),
                );
                let got = serde_json::to_string(&recorded).unwrap_or_default();
                state.1.push(format!("expected {wanted}, got {got}"));
                Err(HttpError::new(
                    UnansweredKind::Refused,
                    &request.url,
                    UNRECORDED,
                ))
            }
        }
    }
}

/// An `Http` that sends through another and records each exchange with its
/// secrets redacted, scrubbed when it is handed over. It keeps the value of
/// every secret it sends, and refuses to hand over a recording holding one.
#[derive(Debug)]
pub struct Recorder<H> {
    inner: H,
    exchanges: Mutex<Vec<Exchange>>,
    secrets: Mutex<Vec<String>>,
}

impl<H: Http> Recorder<H> {
    /// A recorder sending through `inner`.
    #[must_use]
    pub fn new(inner: H) -> Self {
        Self {
            inner,
            exchanges: Mutex::new(Vec::new()),
            secrets: Mutex::new(Vec::new()),
        }
    }

    /// What it recorded, with `scrub` applied, once neither the recording nor
    /// the scrubbed fixture holds a secret it sent and [`Fixture::audit`]
    /// finds no credential in the scrubbed fixture.
    ///
    /// # Errors
    ///
    /// Each credential the recording holds, so it is never written.
    pub fn fixture(&self, scrub: &Scrub) -> Result<Fixture, String> {
        let recorded = Fixture {
            exchanges: lock(&self.exchanges).clone(),
        };
        let secrets = lock(&self.secrets).clone();
        verdict(&handed(&recorded.texts(), &secrets))?;
        let scrubbed = scrub.applied(&recorded);
        scrubbed.audit(&secrets)?;
        Ok(scrubbed)
    }
}

impl<H: Http> Http for Recorder<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let recorded = Recorded::of(&request);
        lock(&self.secrets).extend(secrets(&request));
        let response = self.inner.send(request).await?;
        if response.body.is_none() {
            return Ok(response);
        }
        let exchange = Exchange {
            request: recorded,
            response: Answer::of(&response),
        };
        lock(&self.exchanges).push(exchange);
        Ok(response)
    }
}

#[cfg(test)]
mod tests;
