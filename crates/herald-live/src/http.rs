use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::percent;
use lunarlight_url::Url;
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use rustls::{ClientConfig, RootCertStore};
use serde_json::Value;

use crate::check::Failure;

/// The longest one request may take.
const TIMEOUT: Duration = Duration::from_secs(60);
/// The most of an answer's body a failure quotes.
const QUOTED: usize = 2000;
/// What the checks call themselves to every service.
const USER_AGENT: &str = "herald-live (https://github.com/nightworksio/herald)";

/// A service's API at one base URL, every request carrying its headers.
pub(crate) struct Api {
    client: Client,
    base: String,
    headers: Vec<(HeaderName, HeaderValue)>,
}

/// A service's answer.
pub(crate) struct Answer {
    pub(crate) status: u16,
    /// What the body is, as its `Content-Type` names it, where it does.
    pub(crate) kind: Option<String>,
    pub(crate) body: Vec<u8>,
    what: String,
}

impl Answer {
    /// The answer, where its status is a success; else a failure quoting it.
    pub(crate) fn ok(self) -> Result<Self, Failure> {
        if (200..300).contains(&self.status) {
            return Ok(self);
        }
        Err(Failure::new(format!(
            "{} answered {}: {}",
            self.what,
            self.status,
            self.text().chars().take(QUOTED).collect::<String>()
        )))
    }

    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The body, read as JSON.
    pub(crate) fn json(&self) -> Result<Value, Failure> {
        serde_json::from_slice(&self.body)
            .map_err(|error| Failure::new(format!("{} answered no JSON: {error}", self.what)))
    }
}

/// How a request's body is sent.
#[derive(Clone, Copy)]
pub(crate) enum Body<'a> {
    None,
    Json(&'a Value),
    Form(&'a [(&'a str, &'a str)]),
}

impl Api {
    pub(crate) fn new(base: &str) -> Result<Self, Failure> {
        Ok(Self {
            client: client()?,
            base: base.trim_end_matches('/').to_owned(),
            headers: Vec::new(),
        })
    }

    /// The API with the header `name` set to `value` on every request.
    pub(crate) fn header(mut self, name: &'static str, value: &str) -> Result<Self, Failure> {
        let mut value = HeaderValue::from_str(value)
            .map_err(|_| Failure::new(format!("the {name} header could not be written")))?;
        value.set_sensitive(true);
        self.headers.push((HeaderName::from_static(name), value));
        Ok(self)
    }

    /// The API with `secret` as its bearer token.
    pub(crate) fn bearer(self, secret: &str) -> Result<Self, Failure> {
        self.header("authorization", &format!("Bearer {secret}"))
    }

    /// The URL of `path` under the base, with `query`.
    pub(crate) fn url(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, Failure> {
        let joined = format!("{}{path}", self.base);
        let written = match (query.is_empty(), joined.contains('?')) {
            (true, _) => joined.clone(),
            (false, asked) => format!("{joined}{}{}", if asked { '&' } else { '?' }, form(query)),
        };
        Url::parse(&written).map_err(|error| Failure::new(format!("{joined} is no URL: {error}")))
    }

    pub(crate) fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Answer, Failure> {
        self.send("GET", path, query, Body::None)
    }

    pub(crate) fn delete(&self, path: &str) -> Result<Answer, Failure> {
        self.send("DELETE", path, &[], Body::None)
    }

    /// `method` on `path` with `query` and `body`, answered whatever its
    /// status; a request that got no answer fails.
    pub(crate) fn send(
        &self,
        method: &str,
        path: &str,
        query: &[(&str, &str)],
        body: Body<'_>,
    ) -> Result<Answer, Failure> {
        let url = self.url(path, query)?;
        let what = format!("{method} {}{}", url.origin(), url.path());
        let method = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|_| Failure::new(format!("{method} is no method")))?;
        let mut request: RequestBuilder = self.client.request(method, url.expose_href());
        for (name, value) in &self.headers {
            request = request.header(name, value);
        }
        request = match body {
            Body::None => request,
            Body::Json(value) => request
                .header("content-type", "application/json")
                .body(value.to_string()),
            Body::Form(pairs) => request
                .header("content-type", "application/x-www-form-urlencoded")
                .body(form(pairs)),
        };
        let answer = request.send().map_err(|error| {
            Failure::new(format!("{what} got no answer: {}", error.without_url()))
        })?;
        let status = answer.status().as_u16();
        let kind = answer
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|kind| kind.to_str().ok())
            .map(str::to_owned);
        let body = answer
            .bytes()
            .map_err(|error| {
                Failure::new(format!(
                    "{what}'s answer could not be read: {}",
                    error.without_url()
                ))
            })?
            .to_vec();
        Ok(Answer {
            status,
            kind,
            body,
            what,
        })
    }
}

/// `pairs` written as a URL-encoded form.
pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| {
            format!(
                "{}={}",
                percent::form(name.as_bytes()),
                percent::form(value.as_bytes())
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn client() -> Result<Client, Failure> {
    let roots: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    let tls = ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|error| Failure::new(format!("TLS could not be set up: {error}")))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Client::builder()
        .tls_backend_preconfigured(tls)
        .user_agent(USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| Failure::new(format!("no HTTP client could be built: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_and_query_join_the_base() {
        let api = Api::new("https://api.example/v1/").unwrap();
        assert_eq!(
            api.url("/items", &[("q", "a b"), ("n", "2")])
                .unwrap()
                .expose_href(),
            "https://api.example/v1/items?q=a+b&n=2"
        );
    }

    #[test]
    fn a_failed_answer_names_its_request() {
        let answer = Answer {
            status: 404,
            kind: None,
            body: b"gone".to_vec(),
            what: "GET https://api.example/items".to_owned(),
        };
        assert_eq!(
            answer.ok().err(),
            Some(Failure::new(
                "GET https://api.example/items answered 404: gone"
            ))
        );
    }

    #[test]
    fn a_form_is_url_encoded() {
        assert_eq!(form(&[("a", "b c"), ("d", "&")]), "a=b+c&d=%26");
    }
}
