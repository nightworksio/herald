//! `herald lambda`: herald as an AWS Lambda function on a custom runtime
//! (ADR-0017). Each invocation is taken from Lambda's runtime API:
//! - a request to the function's URL, or through an HTTP API, is answered
//!   at once, and the work it leaves is handed to the function again as an
//!   event invocation, or done before answering where it cannot be handed;
//! - work handed in so is done over the request, answered again;
//! - a scheduled event polls the sources, runs a merge round, keeps house
//!   and forgets the keys read longest ago.
//!
//! Before it takes the first, it reads herald's secrets from the AWS Secrets
//! Manager secret [`SECRETS_ARN`] names, where it names one (ADR-0135).

use std::cell::RefCell;
use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use herald_aws::{
    ACCESS_KEY_ID, ENDPOINT_URL, Endpoint, REGION, SECRET_ACCESS_KEY, SESSION_TOKEN, Signing,
    Unsigned, base_refused, configured, region_refused, signed,
};
use herald_compose::{Composed, Host as _, Hosting, Left, Told};
use herald_config::{Config, Uses};
use herald_core::media;
use herald_environment::{EnvSecrets, SystemClock};
use herald_flows::{Admission, Inbound, Reply};
use herald_ports::{Answered as _, Answering as _};
use herald_server::Heard;
use jiff::Timestamp;
use lunarlight_clock::Clock as _;
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText, Secrets as _};
use serde_json::{Value, json};

use super::output::Logged;
use super::serving::heard_lines;
use super::stores::Native;
use super::{Connect, Connection, STOPPED};

/// Where Lambda's runtime API is, as Lambda sets it.
const RUNTIME_API: &str = "AWS_LAMBDA_RUNTIME_API";
/// The function's own name, as Lambda sets it.
const FUNCTION: &str = "AWS_LAMBDA_FUNCTION_NAME";
/// The credentials of the function's role, as Lambda sets them.
pub(crate) const CREDENTIALS: [&str; 3] = [ACCESS_KEY_ID, SECRET_ACCESS_KEY, SESSION_TOKEN];
/// The service the function's invocations are signed for.
const SERVICE: &str = "lambda";
/// The version of the runtime API every path names.
const VERSION: &str = "2018-06-01";
/// The variable naming the AWS Secrets Manager secret herald's secrets are
/// read from (ADR-0135).
pub(crate) const SECRETS_ARN: &str = "HERALD_SECRETS_ARN";
/// The service herald's secrets are read from, as its endpoint names it.
const SECRETS_SERVICE: &str = "secretsmanager";
/// Secrets Manager's identifier, as the variable naming its endpoint,
/// `AWS_ENDPOINT_URL_SECRETS_MANAGER`, writes it.
const SECRETS_ENDPOINT: &str = "secrets_manager";
/// What a request to Secrets Manager's JSON API carries.
const SECRETS_JSON: &str = "application/x-amz-json-1.1";
/// The action reading a secret's value.
const GET_SECRET_VALUE: &str = "secretsmanager.GetSecretValue";
/// What an event handing the function its own work says it is.
const WORK: &str = "work";
/// The variable setting the most an event invocation may carry, in bytes.
pub(crate) const EVENT_MOST: &str = "HERALD_LAMBDA_EVENT_MOST";
/// The most an asynchronous invocation's payload may hold where
/// `HERALD_LAMBDA_EVENT_MOST` is unset, as Lambda's quotas give it:
/// <https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html>.
pub(crate) const EVENT_LIMIT: usize = 1024 * 1024;

/// Why the function's role, or how it hands itself work, could not be read.
enum Unread {
    /// A variable Lambda sets is not set.
    Unset(&'static str),
    /// A variable is set to what no request can be signed for, and why.
    Unsigned(String),
}

/// The function's region and its role's credentials, as Lambda sets them.
struct Role {
    region: String,
    access_key_id: Secret<String>,
    secret_access_key: Secret<String>,
    session_token: Option<Secret<String>>,
}

impl Role {
    /// The function's region and its role's credentials.
    ///
    /// # Errors
    ///
    /// The variable Lambda left unset, or a region no request can be signed
    /// for.
    async fn read(vars: &BTreeMap<String, String>) -> Result<Self, Unread> {
        let secrets = EnvSecrets::from_vars(vars.clone());
        let [id, key, token] = CREDENTIALS;
        let region = vars.get(REGION).ok_or(Unread::Unset(REGION))?.clone();
        if let Some(why) = region_refused(&region) {
            return Err(Unread::Unsigned(format!("{REGION} is set, but {why}")));
        }
        Ok(Self {
            region,
            access_key_id: secrets.get(id).await.map_err(|_| Unread::Unset(id))?,
            secret_access_key: secrets.get(key).await.map_err(|_| Unread::Unset(key))?,
            session_token: secrets.get(token).await.ok(),
        })
    }

    /// Where `service` is reached in the function's region, or where the
    /// variable naming its endpoint, after `variable`, names.
    ///
    /// # Errors
    ///
    /// An endpoint so named that no request can be signed for.
    fn endpoint(
        &self,
        service: &str,
        variable: &str,
        vars: &BTreeMap<String, String>,
    ) -> Result<Endpoint, String> {
        let given = configured(variable, |name| vars.get(name).map(String::as_str));
        if let Some(why) = given.and_then(base_refused) {
            return Err(format!(
                "{ENDPOINT_URL}_{} or {ENDPOINT_URL} names an endpoint for {service}, but {why}",
                variable.to_ascii_uppercase()
            ));
        }
        Ok(Endpoint::new(service, &self.region, given))
    }

    /// `request` to `service` at `endpoint`'s `path`, of the media `kind`,
    /// with the `x-amz-` headers `amz`, signed with the role's credentials
    /// at `now`.
    ///
    /// # Errors
    ///
    /// Why it cannot be signed, so that it is not sent.
    fn signed(
        &self,
        request: Request,
        (endpoint, path): (&Endpoint, &str),
        service: &str,
        (kind, amz): (&str, &[(&str, &str)]),
        now: Timestamp,
    ) -> Result<Request, Unsigned> {
        signed(
            request,
            &endpoint.canonical(path),
            Some(kind),
            amz,
            &Signing {
                access_key_id: &self.access_key_id,
                secret_access_key: &self.secret_access_key,
                session_token: self.session_token.as_ref(),
                region: &self.region,
                service,
                host: endpoint.host(),
            },
            now,
        )
    }
}

/// How the function hands itself work: its name, where Lambda is reached,
/// and its role.
struct Handing {
    function: String,
    endpoint: Endpoint,
    role: Role,
    most: usize,
}

impl Handing {
    /// How the function hands itself work, where Lambda set all it needs.
    ///
    /// # Errors
    ///
    /// The variable Lambda left unset, or a region or an endpoint no
    /// request can be signed for.
    async fn read(vars: &BTreeMap<String, String>) -> Result<Self, Unread> {
        let role = Role::read(vars).await?;
        Ok(Self {
            function: vars.get(FUNCTION).ok_or(Unread::Unset(FUNCTION))?.clone(),
            endpoint: role
                .endpoint(SERVICE, SERVICE, vars)
                .map_err(Unread::Unsigned)?,
            role,
            most: vars
                .get(EVENT_MOST)
                .and_then(|most| most.parse().ok())
                .filter(|most| *most > 0)
                .unwrap_or(EVENT_LIMIT),
        })
    }

    /// The request that invokes the function with the event `event`, not
    /// waiting for it to finish, signed at `now`.
    ///
    /// # Errors
    ///
    /// Why it cannot be signed, so that it is not sent.
    fn invocation(&self, event: Vec<u8>, now: Timestamp) -> Result<Request, Unsigned> {
        let path = format!("/2015-03-31/functions/{}/invocations", self.function);
        let request =
            herald_ports::request(Method::Post, SecretText::plain(self.endpoint.at(&path)))
                .body(event);
        self.role.signed(
            request,
            (&self.endpoint, &path),
            SERVICE,
            (media::JSON, &[("Invocation-Type", "Event")]),
            now,
        )
    }
}

/// herald's secrets as the Secrets Manager secret `arn` holds them, read
/// with the function's role (ADR-0135).
///
/// # Errors
///
/// Where the role is not set, or the secret cannot be read or holds no JSON
/// object of each secret's name and its text. No error names a value.
pub(crate) async fn managed(
    arn: &str,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> Result<BTreeMap<String, String>, String> {
    let role = Role::read(vars).await.map_err(|unread| match unread {
        Unread::Unset(unset) => {
            format!("{SECRETS_ARN} names a secret, and {unset} is not set to read it with")
        }
        Unread::Unsigned(why) => format!("{SECRETS_ARN} names a secret, and {why}"),
    })?;
    let endpoint = role
        .endpoint(SECRETS_SERVICE, SECRETS_ENDPOINT, vars)
        .map_err(|why| format!("{SECRETS_ARN} names a secret, and {why}"))?;
    let http = connect.reach(endpoint.url())?;
    let body = json!({ "SecretId": arn }).to_string().into_bytes();
    let request =
        herald_ports::request(Method::Post, SecretText::plain(endpoint.at("/"))).body(body);
    let request = role.signed(
        request,
        (&endpoint, "/"),
        SECRETS_SERVICE,
        (SECRETS_JSON, &[("Target", GET_SECRET_VALUE)]),
        SystemClock.now(),
    );
    let unread = |why: String| format!("the secret {arn} could not be read: {why}");
    let request = request.map_err(|unsigned| unread(unsigned.to_string()))?;
    let response = http
        .answer(request)
        .await
        .map_err(|error| unread(error.to_string()))?;
    if !response.succeeded() {
        return Err(unread(format!(
            "Secrets Manager answered {}{}",
            response.status,
            refusal(response.whole())
        )));
    }
    held(arn, response.whole())
}

/// The kind of error Secrets Manager's answer `body` names, after a colon,
/// where it names one.
fn refusal(body: &[u8]) -> String {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|answer| {
            let kind = answer.get("__type")?.as_str()?;
            Some(format!(
                ", {}",
                kind.rsplit_once('#').map_or(kind, |(_, kind)| kind)
            ))
        })
        .unwrap_or_default()
}

/// The secrets the answer `body` to `GetSecretValue` for `arn` holds: its
/// `SecretString`, one JSON object of each secret's name and its text.
///
/// # Errors
///
/// Where it holds no such object, naming the first name whose value is not
/// text, and never a value.
fn held(arn: &str, body: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let unheld =
        || format!("the secret {arn} holds no JSON object of each secret's name and its text");
    let answer: Value = serde_json::from_slice(body).map_err(|_| unheld())?;
    let text = answer
        .get("SecretString")
        .and_then(Value::as_str)
        .ok_or_else(unheld)?;
    let object: serde_json::Map<String, Value> =
        serde_json::from_str(text).map_err(|_| unheld())?;
    object
        .into_iter()
        .map(|(name, value)| match value {
            Value::String(text) => Ok((name, text)),
            _ => Err(format!(
                "the secret {arn} holds {name} as something other than text"
            )),
        })
        .collect()
}

/// A request a function URL or an HTTP API carried, as herald reads it.
struct Carried {
    method: String,
    path: String,
    query: Option<String>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Carried {
    /// The request an HTTP API's event of payload version 2.0 carries, as a
    /// function URL sends it.
    fn of(event: &Value) -> Option<Self> {
        let method = event.pointer("/requestContext/http/method")?.as_str()?;
        let text = |key: &str| event.get(key).and_then(Value::as_str);
        let headers = event
            .get("headers")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect();
        let body = text("body").unwrap_or_default();
        let body = if event.get("isBase64Encoded").and_then(Value::as_bool) == Some(true) {
            STANDARD.decode(body).ok()?
        } else {
            body.as_bytes().to_vec()
        };
        Some(Self {
            method: method.to_owned(),
            path: text("rawPath").unwrap_or("/").to_owned(),
            query: text("rawQueryString")
                .filter(|query| !query.is_empty())
                .map(ToOwned::to_owned),
            headers,
            body,
        })
    }

    /// The request as the event handing it to the function again writes it.
    fn handed(&self) -> Value {
        json!({
            "herald": WORK,
            "requestContext": { "http": { "method": self.method } },
            "rawPath": self.path,
            "rawQueryString": self.query.clone().unwrap_or_default(),
            "headers": self
                .headers
                .iter()
                .map(|(name, value)| (name.clone(), json!(value)))
                .collect::<serde_json::Map<String, Value>>(),
            "body": STANDARD.encode(&self.body),
            "isBase64Encoded": true,
        })
    }

    fn answered<'a>(&'a self, headers: &'a [(&'a str, &'a str)]) -> Inbound<'a> {
        Inbound {
            method: &self.method,
            path: &self.path,
            query: self.query.as_deref(),
            headers,
            body: &self.body,
            peer: None,
        }
    }
}

/// What an HTTP API answers for `reply`.
pub(crate) fn replied(reply: &Reply) -> Value {
    let (body, encoded) = match std::str::from_utf8(&reply.body) {
        Ok(text) => (text.to_owned(), false),
        Err(_) => (STANDARD.encode(&reply.body), true),
    };
    let mut headers = serde_json::Map::new();
    headers.insert("content-type".to_owned(), reply.kind.into());
    if let Some(after) = reply.retry_after {
        headers.insert("retry-after".to_owned(), after.to_string().into());
    }
    for (name, value) in &reply.headers {
        headers.insert(name.clone(), value.as_str().into());
    }
    json!({
        "statusCode": reply.status,
        "headers": headers,
        "body": body,
        "isBase64Encoded": encoded,
    })
}

/// The function: herald composed on the native host, and the runtime API
/// it takes invocations from.
struct Function<'a, 'o> {
    composed: Composed<'a, Native<'a>>,
    runtime: Connection,
    api: String,
    handing: Option<(Handing, Connection)>,
    out: RefCell<&'a mut Logged<'o>>,
}

impl Function<'_, '_> {
    fn heard(&self, heard: Heard) {
        self.out.borrow_mut().all(heard_lines(heard));
    }

    fn log(&self, told: &Told) {
        self.out.borrow_mut().told(told);
    }

    /// Every invocation taken from the runtime API and answered, until the
    /// runtime API cannot be reached.
    async fn run(self) -> u8 {
        loop {
            let next = herald_ports::request(
                Method::Get,
                SecretText::plain(format!("{}/{VERSION}/runtime/invocation/next", self.api)),
            );
            let invoked = match self.runtime.answer(next).await {
                Ok(invoked) if invoked.succeeded() => invoked,
                Ok(invoked) => {
                    self.log(&Told::error(format!(
                        "the runtime API answered {}; the function stops",
                        invoked.status
                    )));
                    return STOPPED;
                }
                Err(error) => {
                    self.log(&Told::error(format!(
                        "the runtime API could not be reached: {error}; the function stops"
                    )));
                    return STOPPED;
                }
            };
            let id = invoked
                .headers
                .get("Lambda-Runtime-Aws-Request-Id")
                .map(|value| value.expose().to_string())
                .unwrap_or_default();
            let event: Value = serde_json::from_slice(invoked.whole()).unwrap_or(Value::Null);
            let (path, body) = match Box::pin(self.invoked(&event)).await {
                Ok(answer) => ("response", answer),
                Err(why) => {
                    self.log(&Told::error(why.as_str()));
                    (
                        "error",
                        json!({ "errorMessage": why, "errorType": "Unanswered" }),
                    )
                }
            };
            let done = herald_ports::request(
                Method::Post,
                SecretText::plain(format!(
                    "{}/{VERSION}/runtime/invocation/{id}/{path}",
                    self.api
                )),
            )
            .header("Content-Type", SecretText::plain(media::JSON))
            .body(body.to_string().into_bytes());
            if let Err(error) = self.runtime.answer(done).await {
                self.log(&Told::error(format!(
                    "the answer to {id} could not be given: {error}"
                )));
            }
        }
    }

    /// What the function answers `event`.
    async fn invoked(&self, event: &Value) -> Result<Value, String> {
        let composed = &self.composed;
        let handed = event.get("herald").and_then(Value::as_str) == Some(WORK);
        if let Some(carried) = Carried::of(event) {
            let headers: Vec<(&str, &str)> = carried
                .headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            let inbound = carried.answered(&headers);
            if handed {
                if let Some(left) = composed.answer(&inbound, Admission::Again).await.left {
                    self.heard(Heard::Worked(Box::pin(composed.work(left)).await));
                }
                return Ok(json!({}));
            }
            let answered = composed.answer(&inbound, Admission::Once).await;
            if let Some(reason) = answered.refused {
                self.heard(Heard::Refused(reason));
            }
            self.out.borrow_mut().all(answered.said);
            if let Some(left) = answered.left {
                Box::pin(self.leave(left, &carried)).await;
            }
            return Ok(replied(&answered.reply));
        }
        let scheduled = matches!(
            event.get("source").and_then(Value::as_str),
            Some("aws.events" | "aws.scheduler")
        );
        if !scheduled {
            return Err(
                "herald takes requests, its own work and scheduled events alone".to_owned(),
            );
        }
        self.heard(Heard::Polled(composed.poll().await));
        self.heard(Heard::Stepped(composed.merge().await));
        self.heard(Heard::Kept(composed.housekeep().await));
        Ok(json!({}))
    }

    /// Hands `left`, left by `carried`, to the function again, or does it
    /// now where it cannot be handed.
    async fn leave(&self, left: Left, carried: &Carried) {
        if let Some((handing, http)) = &self.handing {
            let now = self.composed.host().clock().now();
            let event = carried.handed().to_string().into_bytes();
            if event.len() > handing.most {
                self.log(&Told::warn(format!(
                    "the work could not be handed on, as its event of {} bytes is larger than the {} bytes {EVENT_MOST} lets an event carry; it is done now",
                    event.len(),
                    handing.most
                )));
            } else {
                let sent = match handing.invocation(event, now) {
                    Ok(request) => http
                        .answer(request)
                        .await
                        .map_err(|error| error.to_string()),
                    Err(unsigned) => Err(unsigned.to_string()),
                };
                match sent {
                    Ok(response) if response.succeeded() => return,
                    Ok(response) => self.log(&Told::warn(format!(
                        "the work could not be handed on, as Lambda answered {}; it is done now",
                        response.status
                    ))),
                    Err(error) => self.log(&Told::warn(format!(
                        "the work could not be handed on: {error}; it is done now"
                    ))),
                }
            }
        }
        self.heard(Heard::Worked(Box::pin(self.composed.work(left)).await));
    }
}

pub(crate) async fn lambda(
    config: Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut Logged<'_>,
) -> Result<u8, String> {
    let api = vars
        .get(RUNTIME_API)
        .filter(|api| !api.is_empty())
        .map(|api| format!("http://{api}"))
        .ok_or_else(|| {
            format!("{RUNTIME_API} is not set; herald lambda runs as a Lambda function's runtime")
        })?;
    let runtime = connect.wait(&api)?;
    let lambda = Hosting::Lambda;
    let held = match vars.get(SECRETS_ARN).filter(|arn| !arn.is_empty()) {
        Some(arn) => managed(arn, vars, connect).await?,
        None => BTreeMap::new(),
    };
    let native = Native::new(vars, connect).holding(held);
    let composed = Composed::new(native, config, lambda, Uses::Serves, lambda.name()).await?;
    let (handing, unhanded) = match Handing::read(vars).await {
        Ok(handing) => {
            let http = connect.reach(handing.endpoint.url())?;
            (Some((handing, http)), None)
        }
        Err(Unread::Unset(unset)) => (None, Some(format!("{unset} is not set"))),
        Err(Unread::Unsigned(why)) => (None, Some(why)),
    };
    let function = Function {
        composed,
        runtime,
        api,
        handing,
        out: RefCell::new(out),
    };
    if let Some(unhanded) = unhanded {
        function.log(&Told::warn(format!(
            "{unhanded}, so the work a request leaves is done before the next request is taken rather than handed to the function again"
        )));
    }
    Ok(Box::pin(function.run()).await)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_secret_holds_an_object_of_texts_and_its_refusal_names_no_value() {
        let arn = "arn:aws:secretsmanager:eu-west-1:1:secret:herald";
        let answer = |secret: &str| json!({ "SecretString": secret }).to_string();
        assert_eq!(
            held(arn, answer(r#"{"TOKEN":"hunter2"}"#).as_bytes()),
            Ok(BTreeMap::from([("TOKEN".to_owned(), "hunter2".to_owned())]))
        );
        let unheld =
            format!("the secret {arn} holds no JSON object of each secret's name and its text");
        for body in [
            answer("hunter2"),
            answer("[]"),
            json!({ "SecretBinary": "aHVudGVyMg==" }).to_string(),
            "not json".to_owned(),
        ] {
            assert_eq!(held(arn, body.as_bytes()), Err(unheld.clone()), "{body}");
        }
        assert_eq!(
            held(arn, answer(r#"{"TOKEN":7}"#).as_bytes()),
            Err(format!(
                "the secret {arn} holds TOKEN as something other than text"
            ))
        );
        assert_eq!(
            refusal(br#"{"__type":"com.amazonaws#ResourceNotFoundException","message":"m"}"#),
            ", ResourceNotFoundException"
        );
        assert_eq!(
            refusal(br#"{"__type":"AccessDeniedException"}"#),
            ", AccessDeniedException"
        );
        assert_eq!(refusal(b"<html>"), "");
    }

    #[test]
    fn a_request_carries_its_query_only_where_it_has_one() {
        let carried = |query: &str| {
            let event = json!({
                "requestContext": { "http": { "method": "GET" } },
                "rawQueryString": query,
            });
            Carried::of(&event).unwrap().query
        };
        assert_eq!(carried("page=2").as_deref(), Some("page=2"));
        assert_eq!(carried(""), None);
    }
}
