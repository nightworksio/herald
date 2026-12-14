//! Bridges between herald's ports and values and Lunarlight's (ADR-0143):
//! each keeps all a value holds, and refuses a value the other side cannot
//! hold. Every herald crate that hands a value to Lunarlight or takes one
//! from it converts it here.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use herald_ports::{
    Algorithm, Answers, Changed, Clock, Method, Pair, Parameters, Request, Response, Sealing,
    Secret, SecretText, Segment, Stamped, Statement, Timer, Value, Versionstamp,
};
use jiff::Timestamp;

pub use http::{error_to_herald, outcome_to_herald, outcome_to_lunarlight};
pub use kv::kv_error_to_herald;
pub use sql::sql_error_to_herald;

mod http;
mod kv;
mod sql;

/// Why a value has no counterpart on the other side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbridged {
    /// A herald secret that expires: a Lunarlight secret holds no expiry.
    Expiring {
        /// The secret's name.
        name: String,
    },
    /// A Lunarlight secret with no name: every herald secret has one.
    Unnamed,
    /// A `HEAD` request: herald sends none.
    Head,
    /// A request held to the addresses it may connect to: a herald request
    /// holds none.
    Addressed,
    /// Bytes bound to or read from a statement: herald's values hold none.
    Bytes,
    /// A signature algorithm herald neither signs nor checks under.
    Algorithm,
    /// A cipher herald seals nothing with.
    Cipher,
}

impl fmt::Display for Unbridged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expiring { name } => write!(
                f,
                "the secret {name} expires, and a Lunarlight secret holds no expiry"
            ),
            Self::Unnamed => f.write_str("the secret has no name, and every herald secret has one"),
            Self::Head => f.write_str("the request is a HEAD, which herald does not send"),
            Self::Addressed => f.write_str(
                "the request is held to the addresses it may connect to, which a herald request does not hold",
            ),
            Self::Bytes => f.write_str("a value is bytes, which herald binds and reads none of"),
            Self::Algorithm => f.write_str("herald neither signs nor checks under the algorithm"),
            Self::Cipher => f.write_str("herald seals nothing with the cipher"),
        }
    }
}

impl std::error::Error for Unbridged {}

/// A Lunarlight port, as herald's port of the same name.
#[derive(Debug, Clone, Copy)]
pub struct Herald<P>(pub P);

/// A herald port, as Lunarlight's port of the same name.
#[derive(Debug, Clone, Copy)]
pub struct Lunarlight<P>(pub P);

impl<C: lunarlight_clock::Clock> Clock for Herald<C> {
    fn now(&self) -> Timestamp {
        lunarlight_clock::Clock::now(&self.0)
    }
}

impl<C: Clock> lunarlight_clock::Clock for Lunarlight<C> {
    fn now(&self) -> Timestamp {
        Clock::now(&self.0)
    }
}

impl<T: lunarlight_clock::Timer> Timer for Herald<T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        lunarlight_clock::Timer::sleep(&self.0, duration)
    }
}

impl<T: Timer> lunarlight_clock::Timer for Lunarlight<T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        Timer::sleep(&self.0, duration)
    }
}

/// `secret` as Lunarlight holds it, under its name, for Lunarlight to keep
/// and use as its own, as a credential it signs or asks with: one that
/// expires is refused, since Lunarlight would hold it past its expiry. A
/// secret a request carries crosses by [`text_to_lunarlight`].
///
/// # Errors
///
/// [`Unbridged::Expiring`] where it expires.
pub fn secret_to_lunarlight(
    secret: &Secret,
) -> Result<lunarlight_secret::Secret<String>, Unbridged> {
    if secret.expires().is_some() {
        return Err(Unbridged::Expiring {
            name: secret.name().to_owned(),
        });
    }
    Ok(lunarlight_secret::Secret::named(
        secret.name(),
        secret.expose(),
    ))
}

/// `secret` as herald holds it, under its name.
///
/// # Errors
///
/// [`Unbridged::Unnamed`] where it has no name.
pub fn secret_to_herald(secret: &lunarlight_secret::Secret<String>) -> Result<Secret, Unbridged> {
    secret
        .name()
        .map(|name| Secret::new(name, secret.expose().as_str()))
        .ok_or(Unbridged::Unnamed)
}

/// `text` as Lunarlight holds it, segment by segment, each secret under its
/// name. A secret's expiry, which a Lunarlight secret does not hold, does
/// not cross: herald's scrubber, told of each secret a request carries as
/// herald sends it, holds a value sent with an expiry until it can no
/// longer be valid however it is sent again (ADR-0089).
#[must_use]
pub fn text_to_lunarlight(text: &SecretText) -> lunarlight_secret::SecretText {
    text.segments().iter().fold(
        lunarlight_secret::SecretText::default(),
        |bridged, segment| match segment {
            Segment::Plain(plain) => bridged.and(plain.as_str()),
            Segment::Secret(secret) => bridged.and_secret(lunarlight_secret::Secret::named(
                secret.name(),
                secret.expose(),
            )),
        },
    )
}

/// `text` as herald holds it, segment by segment.
///
/// # Errors
///
/// [`Unbridged::Unnamed`] where a secret in it has no name.
pub fn text_to_herald(text: &lunarlight_secret::SecretText) -> Result<SecretText, Unbridged> {
    text.segments()
        .iter()
        .try_fold(SecretText::default(), |bridged, segment| match segment {
            lunarlight_secret::Segment::Plain(plain) => Ok(bridged.then(plain.as_str())),
            lunarlight_secret::Segment::Secret(secret) => {
                Ok(bridged.then_secret(secret_to_herald(secret)?))
            }
        })
}

/// `method` as Lunarlight names it.
#[must_use]
pub const fn method_to_lunarlight(method: Method) -> lunarlight_http::Method {
    match method {
        Method::Get => lunarlight_http::Method::Get,
        Method::Post => lunarlight_http::Method::Post,
        Method::Put => lunarlight_http::Method::Put,
        Method::Patch => lunarlight_http::Method::Patch,
        Method::Delete => lunarlight_http::Method::Delete,
    }
}

/// `method` as herald names it.
///
/// # Errors
///
/// [`Unbridged::Head`] where it is `HEAD`.
pub const fn method_to_herald(method: lunarlight_http::Method) -> Result<Method, Unbridged> {
    match method {
        lunarlight_http::Method::Get => Ok(Method::Get),
        lunarlight_http::Method::Head => Err(Unbridged::Head),
        lunarlight_http::Method::Post => Ok(Method::Post),
        lunarlight_http::Method::Put => Ok(Method::Put),
        lunarlight_http::Method::Patch => Ok(Method::Patch),
        lunarlight_http::Method::Delete => Ok(Method::Delete),
    }
}

/// `request` as Lunarlight holds it, held to no addresses, each secret in
/// its URL and its headers crossing as [`text_to_lunarlight`] has it.
#[must_use]
pub fn request_to_lunarlight(request: Request) -> lunarlight_http::Request {
    let Request {
        method,
        url,
        headers,
        body,
        most,
        sealed,
        repeatable,
    } = request;
    let mut bridged = lunarlight_http::Headers::new();
    for (name, value) in headers {
        bridged.add(name, text_to_lunarlight(&value));
    }
    lunarlight_http::Request {
        method: method_to_lunarlight(method),
        url: text_to_lunarlight(&url),
        headers: bridged,
        body,
        sealed,
        most,
        repeatable,
        addresses: None,
    }
}

/// `request` as herald holds it.
///
/// # Errors
///
/// [`Unbridged::Addressed`] where it is held to addresses,
/// [`Unbridged::Head`] where it is a `HEAD`, and [`Unbridged::Unnamed`]
/// where a secret in its URL or its headers has no name.
pub fn request_to_herald(request: lunarlight_http::Request) -> Result<Request, Unbridged> {
    let lunarlight_http::Request {
        method,
        url,
        headers,
        body,
        sealed,
        most,
        repeatable,
        addresses,
    } = request;
    if addresses.is_some() {
        return Err(Unbridged::Addressed);
    }
    Ok(Request {
        method: method_to_herald(method)?,
        url: text_to_herald(&url)?,
        headers: headers
            .iter()
            .map(|(name, value)| Ok((name.clone(), text_to_herald(value)?)))
            .collect::<Result<_, Unbridged>>()?,
        body,
        most,
        sealed,
        repeatable,
    })
}

/// `response` as Lunarlight holds it: its whole body, and its headers as
/// received ones, each value held as a secret unless its header carries
/// none.
#[must_use]
pub fn response_to_lunarlight(response: Response) -> lunarlight_http::Response {
    let Response {
        status,
        headers,
        body,
    } = response;
    lunarlight_http::Response::new(status, lunarlight_http::Headers::received(headers), body)
}

/// `stamp` as Lunarlight holds it.
#[must_use]
pub fn versionstamp_to_lunarlight(stamp: Versionstamp) -> lunarlight_store::Versionstamp {
    let Versionstamp(stamp) = stamp;
    lunarlight_store::Versionstamp(stamp)
}

/// `stamp` as herald holds it.
#[must_use]
pub fn versionstamp_to_herald(stamp: lunarlight_store::Versionstamp) -> Versionstamp {
    let lunarlight_store::Versionstamp(stamp) = stamp;
    Versionstamp(stamp)
}

/// `stamped` as Lunarlight holds it.
#[must_use]
pub fn stamped_to_lunarlight(stamped: Stamped) -> lunarlight_store::Stamped {
    let Stamped {
        value,
        versionstamp,
    } = stamped;
    lunarlight_store::Stamped {
        value,
        versionstamp: versionstamp_to_lunarlight(versionstamp),
    }
}

/// `stamped` as herald holds it.
#[must_use]
pub fn stamped_to_herald(stamped: lunarlight_store::Stamped) -> Stamped {
    let lunarlight_store::Stamped {
        value,
        versionstamp,
    } = stamped;
    Stamped {
        value,
        versionstamp: versionstamp_to_herald(versionstamp),
    }
}

/// `pair` as Lunarlight holds it.
#[must_use]
pub fn pair_to_lunarlight(pair: Pair) -> lunarlight_store::Pair {
    let Pair { key, value } = pair;
    lunarlight_store::Pair { key, value }
}

/// `pair` as herald holds it.
#[must_use]
pub fn pair_to_herald(pair: lunarlight_store::Pair) -> Pair {
    let lunarlight_store::Pair { key, value } = pair;
    Pair { key, value }
}

/// `value` as Lunarlight binds and reads it.
#[must_use]
pub fn value_to_lunarlight(value: Value) -> lunarlight_store::Value {
    match value {
        Value::Null => lunarlight_store::Value::Null,
        Value::Integer(integer) => lunarlight_store::Value::Integer(integer),
        Value::Text(text) => lunarlight_store::Value::Text(text),
    }
}

/// `value` as herald binds and reads it.
///
/// # Errors
///
/// [`Unbridged::Bytes`] where it is bytes.
pub fn value_to_herald(value: lunarlight_store::Value) -> Result<Value, Unbridged> {
    match value {
        lunarlight_store::Value::Null => Ok(Value::Null),
        lunarlight_store::Value::Integer(integer) => Ok(Value::Integer(integer)),
        lunarlight_store::Value::Text(text) => Ok(Value::Text(text)),
        lunarlight_store::Value::Bytes(_) => Err(Unbridged::Bytes),
    }
}

/// `answers` as Lunarlight names it.
#[must_use]
pub const fn answers_to_lunarlight(answers: Answers) -> lunarlight_store::Answers {
    match answers {
        Answers::Rows => lunarlight_store::Answers::Rows,
        Answers::Changes => lunarlight_store::Answers::Changes,
    }
}

/// `answers` as herald names it.
#[must_use]
pub const fn answers_to_herald(answers: lunarlight_store::Answers) -> Answers {
    match answers {
        lunarlight_store::Answers::Rows => Answers::Rows,
        lunarlight_store::Answers::Changes => Answers::Changes,
    }
}

/// `statement` as Lunarlight holds it, its SQL as it is.
#[must_use]
pub fn statement_to_lunarlight(statement: Statement) -> lunarlight_store::Statement {
    let Statement {
        sql,
        params,
        answers,
    } = statement;
    lunarlight_store::Statement {
        sql,
        params: params.into_iter().map(value_to_lunarlight).collect(),
        answers: answers_to_lunarlight(answers),
    }
}

/// `statement` as herald holds it, its SQL as it is.
///
/// # Errors
///
/// [`Unbridged::Bytes`] where it binds bytes.
pub fn statement_to_herald(statement: lunarlight_store::Statement) -> Result<Statement, Unbridged> {
    let lunarlight_store::Statement {
        sql,
        params,
        answers,
    } = statement;
    Ok(Statement {
        sql,
        params: params
            .into_iter()
            .map(value_to_herald)
            .collect::<Result<_, _>>()?,
        answers: answers_to_herald(answers),
    })
}

/// `changed` as Lunarlight holds a statement's answer.
#[must_use]
pub fn changed_to_lunarlight(changed: Changed) -> lunarlight_store::Answer {
    let Changed { rows, changed } = changed;
    lunarlight_store::Answer {
        rows: rows
            .into_iter()
            .map(|row| row.into_iter().map(value_to_lunarlight).collect())
            .collect(),
        changed,
    }
}

/// `answer` as herald holds what a statement answered.
///
/// # Errors
///
/// [`Unbridged::Bytes`] where a row holds bytes.
pub fn answer_to_herald(answer: lunarlight_store::Answer) -> Result<Changed, Unbridged> {
    let lunarlight_store::Answer { rows, changed } = answer;
    Ok(Changed {
        rows: rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(value_to_herald)
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<_, _>>()?,
        changed,
    })
}

/// The dialect whose statements name their parameters as `parameters`
/// says.
#[must_use]
pub const fn parameters_to_lunarlight(parameters: Parameters) -> lunarlight_store::Dialect {
    match parameters {
        Parameters::Question => lunarlight_store::Dialect::Sqlite,
        Parameters::Dollar => lunarlight_store::Dialect::Postgres,
    }
}

/// How the statements of `dialect` name their parameters.
#[must_use]
pub const fn dialect_to_herald(dialect: lunarlight_store::Dialect) -> Parameters {
    match dialect {
        lunarlight_store::Dialect::Sqlite => Parameters::Question,
        lunarlight_store::Dialect::Postgres => Parameters::Dollar,
    }
}

/// `algorithm` as Lunarlight names it.
#[must_use]
pub const fn algorithm_to_lunarlight(algorithm: Algorithm) -> lunarlight_crypto::Algorithm {
    match algorithm {
        Algorithm::HmacSha256 => lunarlight_crypto::Algorithm::HmacSha256,
        Algorithm::Ed25519 => lunarlight_crypto::Algorithm::Ed25519,
        Algorithm::RsaSha256 => lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
    }
}

/// `algorithm` as herald names it.
///
/// # Errors
///
/// [`Unbridged::Algorithm`] where herald neither signs nor checks under it.
pub const fn algorithm_to_herald(
    algorithm: lunarlight_crypto::Algorithm,
) -> Result<Algorithm, Unbridged> {
    match algorithm {
        lunarlight_crypto::Algorithm::HmacSha256 => Ok(Algorithm::HmacSha256),
        lunarlight_crypto::Algorithm::Ed25519 => Ok(Algorithm::Ed25519),
        lunarlight_crypto::Algorithm::RsaPkcs1Sha256 => Ok(Algorithm::RsaSha256),
        _ => Err(Unbridged::Algorithm),
    }
}

/// `sealing` as Lunarlight holds it, sealed with AES-256-GCM, as herald
/// seals every value.
#[must_use]
pub const fn sealing_to_lunarlight(sealing: Sealing<'_>) -> lunarlight_crypto::Sealing<'_> {
    let Sealing { purpose, bound } = sealing;
    lunarlight_crypto::Sealing::new(purpose, bound)
}

/// `sealing` as herald holds it.
///
/// # Errors
///
/// [`Unbridged::Cipher`] where it is sealed with a cipher other than
/// AES-256-GCM.
pub const fn sealing_to_herald(
    sealing: lunarlight_crypto::Sealing<'_>,
) -> Result<Sealing<'_>, Unbridged> {
    let lunarlight_crypto::Sealing {
        purpose,
        bound,
        cipher,
    } = sealing;
    match cipher {
        lunarlight_crypto::Cipher::Aes256Gcm => Ok(Sealing { purpose, bound }),
        lunarlight_crypto::Cipher::ChaCha20Poly1305 => Err(Unbridged::Cipher),
    }
}

#[cfg(test)]
mod tests;
