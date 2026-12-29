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
use std::pin::pin;

use herald_app::{Application, HostRequest, Reached};
use herald_aws::{
    ACCESS_KEY_ID, ENDPOINT_URL, Endpoint, REGION, SECRET_ACCESS_KEY, SESSION_TOKEN, Signing,
    Unsigned, base_refused, region_refused, signed,
};
use herald_compose::{Answer, Composed, Host as _, Hosting, Left, Told};
use herald_config::{Config, Uses};
use herald_core::{Lines, media};
use herald_crypto::SystemRandom;
use herald_environment::{EnvSecrets, SystemClock};
use herald_flows::Admission;
use herald_ports::{Answered as _, Answering as _};
use herald_server::{Ask, Asks, Heard, Work};
use jiff::Timestamp;
use lunarlight_aws::configured;
use lunarlight_aws::lambda::{PayloadError, RequestPayload, response};
use lunarlight_aws::secrets::{SERVICE as SECRETS_SERVICE, SERVICE_ID as SECRETS_ID};
use lunarlight_aws_lambda::{Failure, Given, Next, RequestId, Runtime, Stopped};
use lunarlight_clock::Clock as _;
use lunarlight_http::{Http as _, Method, Request, Response};
use lunarlight_secret::{Secret, SecretText, Secrets as _};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedReceiver;

use super::output::Logged;
use super::serving::heard_lines;
use super::stores::Native;
use super::{Connect, Connection, STOPPED};

/// The function's own name, as Lambda sets it.
const FUNCTION: &str = "AWS_LAMBDA_FUNCTION_NAME";
/// The credentials of the function's role, as Lambda sets them.
pub(crate) const CREDENTIALS: [&str; 3] = [ACCESS_KEY_ID, SECRET_ACCESS_KEY, SESSION_TOKEN];
/// The service the function's invocations are signed for.
const SERVICE: &str = "lambda";
/// Lambda's identifier, by which the variable naming its endpoint,
/// `AWS_ENDPOINT_URL_LAMBDA`, is read.
const SERVICE_ID: &str = "Lambda";
/// The variable naming the AWS Secrets Manager secret herald's secrets are
/// read from (ADR-0135).
pub(crate) const SECRETS_ARN: &str = "HERALD_SECRETS_ARN";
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
    /// variable naming the endpoint of the service whose identifier is `id`,
    /// after `variable`, names.
    ///
    /// # Errors
    ///
    /// An endpoint so named that no request can be signed for.
    fn endpoint(
        &self,
        service: &str,
        (id, variable): (&str, &str),
        vars: &BTreeMap<String, String>,
    ) -> Result<Endpoint, String> {
        let given = configured(id, |name| vars.get(name).cloned());
        if let Some(why) = given.as_deref().and_then(base_refused) {
            return Err(format!(
                "{ENDPOINT_URL}_{} or {ENDPOINT_URL} names an endpoint for {service}, but {why}",
                variable.to_ascii_uppercase()
            ));
        }
        Ok(Endpoint::new(service, &self.region, given.as_deref()))
    }

    /// `request` to `service`, of the media `kind`, with the `x-amz-`
    /// headers `amz`, signed with the role's credentials at `now`.
    ///
    /// # Errors
    ///
    /// Why it cannot be signed, so that it is not sent.
    fn signed(
        &self,
        request: Request,
        service: &str,
        (kind, amz): (&str, &[(&str, &str)]),
        now: Timestamp,
    ) -> Result<Request, Unsigned> {
        signed(
            request,
            Some(kind),
            amz,
            &Signing {
                access_key_id: &self.access_key_id,
                secret_access_key: &self.secret_access_key,
                session_token: self.session_token.as_ref(),
                region: &self.region,
                service,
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
                .endpoint(SERVICE, (SERVICE_ID, SERVICE), vars)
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
            Request::new(Method::Post, SecretText::plain(self.endpoint.at(&path))).body(event);
        self.role.signed(
            request,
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
        .endpoint(SECRETS_SERVICE, (SECRETS_ID, SECRETS_ENDPOINT), vars)
        .map_err(|why| format!("{SECRETS_ARN} names a secret, and {why}"))?;
    let http = connect.reach(endpoint.url())?;
    let body = json!({ "SecretId": arn }).to_string().into_bytes();
    let request = Request::new(Method::Post, SecretText::plain(endpoint.at("/"))).body(body);
    let request = role.signed(
        request,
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

/// `request` written again as the event handing it to the function, marked
/// as herald's own work.
fn handed(request: &RequestPayload) -> Vec<u8> {
    let written = request.written();
    let mut event: Value = serde_json::from_str(&written.expose()).unwrap_or_default();
    if let Some(event) = event.as_object_mut() {
        event.insert("herald".to_owned(), WORK.into());
    }
    event.to_string().into_bytes()
}

/// What an HTTP API answers for `answered`, as payload 2.0 writes it.
///
/// # Errors
///
/// Where its status is not one Lambda answers with.
pub(crate) fn replied(answered: http::Response<Vec<u8>>) -> Result<SecretText, Failure> {
    response(&Response::from(answered))
        .map_err(|error| Failure::new(Failure::UNWRITABLE_RESPONSE, error.to_string()))
}

/// The function: herald composed on the native host, its application, and
/// the runtime API it takes invocations from.
struct Function<'a, 'o> {
    composed: Composed<'a, Native<'a>>,
    app: Application<Asks>,
    runtime: Connection,
    lambda: Runtime,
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

    /// Says why the function stops, and stops it.
    fn stopped(&self, stopped: &Stopped) -> u8 {
        self.log(&Told::error(format!("{stopped}; the function stops")));
        STOPPED
    }

    /// What the runtime API said to `request`, given for the invocation
    /// `id`, saying so where it was lost.
    ///
    /// # Errors
    ///
    /// Where the runtime API answered with an error of its own.
    async fn given(&self, id: &RequestId, request: Request) -> Result<Given, Stopped> {
        let given = Given::of(self.runtime.send(request).await)?;
        if let Given::Lost(error) = &given {
            self.log(&Told::error(format!(
                "the answer to {id} could not be given: {error}"
            )));
        }
        Ok(given)
    }

    /// Every invocation taken from the runtime API and answered, until the
    /// runtime API cannot be reached or answers with an error of its own,
    /// what the application asks for taken from `asked`.
    async fn run(self, mut asked: UnboundedReceiver<Ask>) -> u8 {
        loop {
            let (id, answered) = match self
                .lambda
                .invoked(self.runtime.send(self.lambda.next()).await)
            {
                Next::Invoked(invocation) => {
                    let answered = Box::pin(self.invoked(invocation.event(), &mut asked)).await;
                    if let Err(failure) = &answered {
                        self.log(&Told::error(failure.message()));
                    }
                    (invocation.context().id().clone(), answered)
                }
                Next::Unanswerable(id, failure) => (id, Err(failure)),
                Next::Again => continue,
                Next::Stop(stopped) => return self.stopped(&stopped),
            };
            let failure = match answered {
                Ok(answer) => match self.given(&id, self.lambda.answer(&id, &answer)).await {
                    Ok(Given::Refused(status)) => Failure::refused(status),
                    Ok(Given::Accepted | Given::Lost(_)) => continue,
                    Err(stopped) => return self.stopped(&stopped),
                },
                Err(failure) => failure,
            };
            if let Err(stopped) = self.given(&id, self.lambda.failure(&id, &failure)).await {
                return self.stopped(&stopped);
            }
        }
    }

    /// What the application answers `request`, its delivery admitted as
    /// `admission` says, each thing it asks for done here.
    async fn reached(
        &self,
        request: &RequestPayload,
        admission: Admission,
        asked: &mut UnboundedReceiver<Ask>,
    ) -> Reached {
        let query = request
            .query()
            .map_or_else(String::new, |query| format!("?{query}"));
        let mut reaching = pin!(
            self.app.reach(HostRequest {
                method: request.method().to_owned(),
                target: format!("{}{query}", request.path()),
                headers: request
                    .headers()
                    .iter()
                    .map(|(name, value)| (name.clone(), value.expose().to_string()))
                    .collect(),
                body: request.body().to_vec(),
                peer: None,
                admission,
            })
        );
        loop {
            tokio::select! {
                reached = &mut reaching => return reached,
                Some(ask) = asked.recv() => {
                    let answer = Box::pin(self.asked(ask.work)).await;
                    drop(ask.answer.send(answer));
                }
            }
        }
    }

    /// What herald answers `work`.
    async fn asked(&self, work: Work) -> Answer {
        match work {
            Work::Request(asked) => {
                asked
                    .through(async |by, inbound| {
                        self.composed.answer(by, inbound, asked.admission).await
                    })
                    .await
            }
            Work::Round(round, authorization) => {
                self.composed.round(round, authorization.as_deref()).await
            }
        }
    }

    /// What the function answers `event`.
    async fn invoked(
        &self,
        event: &[u8],
        asked: &mut UnboundedReceiver<Ask>,
    ) -> Result<SecretText, Failure> {
        let composed = &self.composed;
        let request = match RequestPayload::read(event) {
            Ok(request) => Some(request),
            Err(PayloadError::NotHttp) => None,
            Err(error) => {
                return Err(Failure::new(Failure::UNREADABLE_EVENT, error.to_string()));
            }
        };
        let event: Value = serde_json::from_slice(event).unwrap_or_default();
        if let Some(request) = request {
            let handed = event.get("herald").and_then(Value::as_str) == Some(WORK);
            if handed {
                let again = self.reached(&request, Admission::Again, asked).await;
                if let Some(left) = again.left {
                    self.heard(Heard::Worked(Box::pin(composed.work(left)).await));
                }
                return Ok(SecretText::plain("{}"));
            }
            let answered = self.reached(&request, Admission::Once, asked).await;
            if let Some(reason) = answered.refused {
                self.heard(Heard::Refused(reason));
            }
            self.out.borrow_mut().all(answered.said);
            if let Some(left) = answered.left {
                Box::pin(self.leave(left, &request)).await;
            }
            return replied(answered.response);
        }
        let scheduled = matches!(
            event.get("source").and_then(Value::as_str),
            Some("aws.events" | "aws.scheduler")
        );
        if !scheduled {
            return Err(Failure::new(
                Failure::UNHANDLED_EVENT,
                "herald takes requests, its own work and scheduled events alone",
            ));
        }
        self.heard(Heard::Polled(composed.poll().await));
        self.heard(Heard::Stepped(composed.merge().await));
        self.heard(Heard::Kept(composed.housekeep().await));
        Ok(SecretText::plain("{}"))
    }

    /// Hands `left`, left by `request`, to the function again, or does it
    /// now where it cannot be handed.
    async fn leave(&self, left: Left, request: &RequestPayload) {
        if let Some((handing, http)) = &self.handing {
            let now = self.composed.host().clock().now();
            let event = handed(request);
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
) -> Result<u8, Lines> {
    let lambda =
        Runtime::from_vars(|name| vars.get(name).cloned()).map_err(|error| error.to_string())?;
    let address = vars
        .get(lunarlight_aws_lambda::RUNTIME_API)
        .map_or("", String::as_str);
    let runtime = connect.wait(&format!("http://{address}"))?;
    let hosting = Hosting::Lambda;
    let held = match vars.get(SECRETS_ARN).filter(|arn| !arn.is_empty()) {
        Some(arn) => managed(arn, vars, connect).await?,
        None => BTreeMap::new(),
    };
    let native = Native::new(vars, connect).holding(held);
    let composed = Composed::new(native, config, hosting, Uses::Serves, hosting.name()).await?;
    let (asks, asked) = Asks::new();
    let app = Application::new(composed.config(), asks, composed.keeps(), SystemRandom)
        .map_err(|error| error.to_string())?;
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
        app,
        runtime,
        lambda,
        handing,
        out: RefCell::new(out),
    };
    if let Some(unhanded) = unhanded {
        function.log(&Told::warn(format!(
            "{unhanded}, so the work a request leaves is done before the next request is taken rather than handed to the function again"
        )));
    }
    Ok(Box::pin(function.run(asked)).await)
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
}
