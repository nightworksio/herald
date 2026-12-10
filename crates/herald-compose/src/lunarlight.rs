//! Bridges between herald's ports and values and Lunarlight's (ADR-0143):
//! each keeps all a value holds, and refuses a value the other side cannot
//! hold.

use std::fmt;
use std::future::Future;
use std::time::Duration;

use herald_ports::{
    Algorithm, Answers, Changed, Clock, Method, Pair, Parameters, Request, Response, Sealing,
    Secret, SecretText, Segment, Stamped, Statement, Timer, Value, Versionstamp,
};
use jiff::Timestamp;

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

/// `secret` as Lunarlight holds it, under its name.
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

/// `text` as Lunarlight holds it, segment by segment.
///
/// # Errors
///
/// [`Unbridged::Expiring`] where a secret in it expires.
pub fn text_to_lunarlight(text: &SecretText) -> Result<lunarlight_secret::SecretText, Unbridged> {
    text.segments().iter().try_fold(
        lunarlight_secret::SecretText::default(),
        |bridged, segment| match segment {
            Segment::Plain(plain) => Ok(bridged.then(plain.as_str())),
            Segment::Secret(secret) => Ok(bridged.then_secret(secret_to_lunarlight(secret)?)),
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

/// `request` as Lunarlight holds it, held to no addresses.
///
/// # Errors
///
/// [`Unbridged::Expiring`] where a secret in its URL or its headers expires.
pub fn request_to_lunarlight(request: Request) -> Result<lunarlight_http::Request, Unbridged> {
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
        bridged.add(name, text_to_lunarlight(&value)?);
    }
    Ok(lunarlight_http::Request {
        method: method_to_lunarlight(method),
        url: text_to_lunarlight(&url)?,
        headers: bridged,
        body,
        sealed,
        most,
        repeatable,
        addresses: None,
    })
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

/// `sealing` as Lunarlight holds it.
#[must_use]
pub const fn sealing_to_lunarlight(sealing: Sealing<'_>) -> lunarlight_crypto::Sealing<'_> {
    let Sealing { purpose, bound } = sealing;
    lunarlight_crypto::Sealing { purpose, bound }
}

/// `sealing` as herald holds it.
#[must_use]
pub const fn sealing_to_herald(sealing: lunarlight_crypto::Sealing<'_>) -> Sealing<'_> {
    let lunarlight_crypto::Sealing { purpose, bound } = sealing;
    Sealing { purpose, bound }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::Mutex;

    use super::*;

    fn token() -> Secret {
        Secret::new("TOKEN", "hunter2")
    }

    fn lunarlights_token() -> lunarlight_secret::Secret<String> {
        lunarlight_secret::Secret::named("TOKEN", "hunter2")
    }

    fn expiring() -> Secret {
        Secret::expiring(
            "MINTED",
            "ghs_1",
            Timestamp::from_second(1_800_000_000).unwrap(),
        )
    }

    fn unnamed() -> lunarlight_secret::Secret<String> {
        lunarlight_secret::Secret::new("hunter2")
    }

    #[test]
    fn a_named_secret_crosses_either_way_whole() {
        assert_eq!(secret_to_lunarlight(&token()), Ok(lunarlights_token()));
        assert_eq!(secret_to_herald(&lunarlights_token()), Ok(token()));
        let crossed = secret_to_herald(&lunarlights_token()).unwrap();
        assert_eq!(crossed.expires(), None);
        assert_eq!(crossed.expose(), "hunter2");
    }

    #[test]
    fn an_expiring_secret_or_an_unnamed_one_does_not_cross() {
        assert_eq!(
            secret_to_lunarlight(&expiring()),
            Err(Unbridged::Expiring {
                name: "MINTED".to_owned()
            })
        );
        assert_eq!(secret_to_herald(&unnamed()), Err(Unbridged::Unnamed));
    }

    fn texts() -> (SecretText, lunarlight_secret::SecretText) {
        (
            SecretText::plain("Bot ").then_secret(token()).then("!"),
            lunarlight_secret::SecretText::plain("Bot ")
                .then_secret(lunarlights_token())
                .then("!"),
        )
    }

    #[test]
    fn a_text_crosses_either_way_segment_by_segment() {
        let (heralds, lunarlights) = texts();
        assert_eq!(text_to_lunarlight(&heralds), Ok(lunarlights.clone()));
        assert_eq!(text_to_herald(&lunarlights), Ok(heralds));
        assert_eq!(
            text_to_lunarlight(&SecretText::default()),
            Ok(lunarlight_secret::SecretText::default())
        );
    }

    #[test]
    fn a_text_holding_a_secret_that_cannot_cross_does_not() {
        assert_eq!(
            text_to_lunarlight(&SecretText::plain("Bearer ").then_secret(expiring())),
            Err(Unbridged::Expiring {
                name: "MINTED".to_owned()
            })
        );
        assert_eq!(
            text_to_herald(&lunarlight_secret::SecretText::plain("Bearer ").then_secret(unnamed())),
            Err(Unbridged::Unnamed)
        );
    }

    const METHODS: [(Method, lunarlight_http::Method); 5] = [
        (Method::Get, lunarlight_http::Method::Get),
        (Method::Post, lunarlight_http::Method::Post),
        (Method::Put, lunarlight_http::Method::Put),
        (Method::Patch, lunarlight_http::Method::Patch),
        (Method::Delete, lunarlight_http::Method::Delete),
    ];

    #[test]
    fn each_method_herald_sends_crosses_either_way_and_a_head_does_not() {
        for (heralds, lunarlights) in METHODS {
            assert_eq!(method_to_lunarlight(heralds), lunarlights);
            assert_eq!(method_to_herald(lunarlights), Ok(heralds));
        }
        assert_eq!(
            method_to_herald(lunarlight_http::Method::Head),
            Err(Unbridged::Head)
        );
    }

    fn requests() -> (Request, lunarlight_http::Request) {
        let (heralds, lunarlights) = texts();
        (
            Request::new(Method::Post, SecretText::plain("https://example.org/a"))
                .header("Authorization", heralds)
                .header("Accept", SecretText::plain("application/json"))
                .sealed_body("sealed")
                .at_most(10)
                .repeatable(),
            lunarlight_http::Request::new(
                lunarlight_http::Method::Post,
                lunarlight_secret::SecretText::plain("https://example.org/a"),
            )
            .header("Authorization", lunarlights)
            .header(
                "Accept",
                lunarlight_secret::SecretText::plain("application/json"),
            )
            .sealed_body("sealed")
            .at_most(10)
            .repeatable(),
        )
    }

    #[test]
    fn a_request_crosses_either_way_whole() {
        let (heralds, lunarlights) = requests();
        assert_eq!(
            request_to_lunarlight(heralds.clone()),
            Ok(lunarlights.clone())
        );
        assert_eq!(request_to_herald(lunarlights), Ok(heralds));
        let plain = Request::new(Method::Get, SecretText::plain("https://example.org"));
        assert_eq!(
            request_to_lunarlight(plain.clone()).and_then(request_to_herald),
            Ok(plain)
        );
    }

    #[test]
    fn a_request_holding_an_expiring_secret_does_not_cross_to_lunarlight() {
        let minted = || SecretText::plain("Bearer ").then_secret(expiring());
        let refused = Err(Unbridged::Expiring {
            name: "MINTED".to_owned(),
        });
        let (heralds, _) = requests();
        assert_eq!(
            request_to_lunarlight(heralds.clone().header("Authorization", minted())),
            refused
        );
        assert_eq!(
            request_to_lunarlight(Request {
                url: minted(),
                ..heralds
            }),
            refused
        );
    }

    #[test]
    fn a_request_herald_cannot_hold_does_not_cross_to_herald() {
        let (_, lunarlights) = requests();
        let addressed = lunarlight_http::Request {
            addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
            ..lunarlights.clone()
        };
        assert_eq!(request_to_herald(addressed), Err(Unbridged::Addressed));
        let unaddressable = lunarlight_http::Request {
            addresses: Some(Vec::new()),
            ..lunarlights.clone()
        };
        assert_eq!(request_to_herald(unaddressable), Err(Unbridged::Addressed));
        let head = lunarlight_http::Request {
            method: lunarlight_http::Method::Head,
            ..lunarlights.clone()
        };
        assert_eq!(request_to_herald(head), Err(Unbridged::Head));
        let unnamed_url = lunarlight_http::Request {
            url: lunarlight_secret::SecretText::secret(unnamed()),
            ..lunarlights.clone()
        };
        assert_eq!(request_to_herald(unnamed_url), Err(Unbridged::Unnamed));
        let unnamed_header = lunarlights.header(
            "Authorization",
            lunarlight_secret::SecretText::secret(unnamed()),
        );
        assert_eq!(request_to_herald(unnamed_header), Err(Unbridged::Unnamed));
    }

    #[test]
    fn a_response_crosses_to_lunarlight_whole_its_headers_as_received() {
        let response = Response {
            status: 201,
            headers: vec![
                ("Content-Type".to_owned(), "application/json".to_owned()),
                ("Set-Cookie".to_owned(), "session=s3cret".to_owned()),
                ("set-cookie".to_owned(), "theme=dark".to_owned()),
            ],
            body: b"{}".to_vec(),
        };
        let crossed = response_to_lunarlight(response.clone());
        assert_eq!(crossed.status, 201);
        let exposed: Vec<(String, String)> = crossed
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
            .collect();
        assert_eq!(exposed, response.headers);
        assert_eq!(
            crossed.headers.to_string(),
            "Content-Type: application/json\nSet-Cookie: [REDACTED]\nset-cookie: [REDACTED]"
        );
        assert_eq!(crossed.body, Some(b"{}".to_vec()));
    }

    #[test]
    fn a_stored_value_crosses_either_way_whole() {
        let heralds = Stamped {
            value: b"value".to_vec(),
            versionstamp: Versionstamp("v1".to_owned()),
        };
        let lunarlights = lunarlight_store::Stamped {
            value: b"value".to_vec(),
            versionstamp: lunarlight_store::Versionstamp("v1".to_owned()),
        };
        assert_eq!(stamped_to_lunarlight(heralds.clone()), lunarlights);
        assert_eq!(stamped_to_herald(lunarlights), heralds);
        assert_eq!(
            versionstamp_to_lunarlight(Versionstamp("v2".to_owned())),
            lunarlight_store::Versionstamp("v2".to_owned())
        );
        assert_eq!(
            versionstamp_to_herald(lunarlight_store::Versionstamp("v2".to_owned())),
            Versionstamp("v2".to_owned())
        );
    }

    #[test]
    fn a_pair_crosses_either_way_whole() {
        let key = vec!["herald".to_owned(), "a".to_owned()];
        let heralds = Pair {
            key: key.clone(),
            value: b"value".to_vec(),
        };
        let lunarlights = lunarlight_store::Pair {
            key,
            value: b"value".to_vec(),
        };
        assert_eq!(pair_to_lunarlight(heralds.clone()), lunarlights);
        assert_eq!(pair_to_herald(lunarlights), heralds);
    }

    fn values() -> [(Value, lunarlight_store::Value); 3] {
        [
            (Value::Null, lunarlight_store::Value::Null),
            (Value::Integer(-7), lunarlight_store::Value::Integer(-7)),
            (
                Value::Text("text".to_owned()),
                lunarlight_store::Value::Text("text".to_owned()),
            ),
        ]
    }

    #[test]
    fn each_value_herald_holds_crosses_either_way_and_bytes_do_not() {
        for (heralds, lunarlights) in values() {
            assert_eq!(value_to_lunarlight(heralds.clone()), lunarlights);
            assert_eq!(value_to_herald(lunarlights), Ok(heralds));
        }
        assert_eq!(
            value_to_herald(lunarlight_store::Value::Bytes(b"b".to_vec())),
            Err(Unbridged::Bytes)
        );
    }

    #[test]
    fn what_a_statement_answers_with_crosses_either_way() {
        for (heralds, lunarlights) in [
            (Answers::Rows, lunarlight_store::Answers::Rows),
            (Answers::Changes, lunarlight_store::Answers::Changes),
        ] {
            assert_eq!(answers_to_lunarlight(heralds), lunarlights);
            assert_eq!(answers_to_herald(lunarlights), heralds);
        }
    }

    #[test]
    fn a_statement_crosses_either_way_its_sql_as_it_is() {
        let sql = "SELECT a FROM t WHERE b = ?1; SELECT c FROM t";
        let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
            values().into_iter().unzip();
        let herald_statement = Statement::change(sql, heralds);
        let lunarlight_statement = lunarlight_store::Statement::change(sql, lunarlights);
        assert_eq!(
            statement_to_lunarlight(herald_statement.clone()),
            lunarlight_statement
        );
        assert_eq!(
            statement_to_herald(lunarlight_statement),
            Ok(herald_statement)
        );
        let bound = lunarlight_store::Statement::query(
            sql,
            vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
        );
        assert_eq!(statement_to_herald(bound), Err(Unbridged::Bytes));
    }

    #[test]
    fn an_answer_crosses_either_way_whole() {
        let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
            values().into_iter().unzip();
        let changed = Changed {
            rows: vec![heralds.clone(), heralds],
            changed: 3,
        };
        let answer = lunarlight_store::Answer {
            rows: vec![lunarlights.clone(), lunarlights],
            changed: 3,
        };
        assert_eq!(changed_to_lunarlight(changed.clone()), answer);
        assert_eq!(answer_to_herald(answer), Ok(changed));
        let bytes = lunarlight_store::Answer::rows(vec![
            vec![lunarlight_store::Value::Null],
            vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
        ]);
        assert_eq!(answer_to_herald(bytes), Err(Unbridged::Bytes));
    }

    #[test]
    fn how_parameters_are_named_crosses_either_way_as_the_dialect_that_names_them_so() {
        for (heralds, lunarlights) in [
            (Parameters::Question, lunarlight_store::Dialect::Sqlite),
            (Parameters::Dollar, lunarlight_store::Dialect::Postgres),
        ] {
            assert_eq!(parameters_to_lunarlight(heralds), lunarlights);
            assert_eq!(dialect_to_herald(lunarlights), heralds);
            for place in [1_u8, 12] {
                assert_eq!(heralds.at(place), lunarlights.at(usize::from(place)));
            }
        }
    }

    #[test]
    fn each_algorithm_herald_names_crosses_either_way_and_no_other_does() {
        let named = [
            (
                Algorithm::HmacSha256,
                lunarlight_crypto::Algorithm::HmacSha256,
            ),
            (Algorithm::Ed25519, lunarlight_crypto::Algorithm::Ed25519),
            (
                Algorithm::RsaSha256,
                lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
            ),
        ];
        for (heralds, lunarlights) in named {
            assert_eq!(algorithm_to_lunarlight(heralds), lunarlights);
            assert_eq!(algorithm_to_herald(lunarlights), Ok(heralds));
        }
        let others = lunarlight_crypto::Algorithm::ALL
            .into_iter()
            .filter(|algorithm| named.iter().all(|(_, known)| known != algorithm));
        assert_eq!(others.clone().count(), 15);
        for other in others {
            assert_eq!(
                algorithm_to_herald(other),
                Err(Unbridged::Algorithm),
                "{other}"
            );
        }
    }

    #[test]
    fn a_sealing_crosses_either_way_whole() {
        let heralds = Sealing {
            purpose: "token",
            bound: b"record",
        };
        let lunarlights = lunarlight_crypto::Sealing::new("token", b"record");
        assert_eq!(sealing_to_lunarlight(heralds), lunarlights);
        assert_eq!(sealing_to_herald(lunarlights), heralds);
    }

    struct Stopped;

    fn stopped() -> Timestamp {
        Timestamp::from_second(1_700_000_000).unwrap()
    }

    impl Clock for Stopped {
        fn now(&self) -> Timestamp {
            stopped()
        }
    }

    impl lunarlight_clock::Clock for Stopped {
        fn now(&self) -> Timestamp {
            stopped()
        }
    }

    #[test]
    fn a_clock_answers_as_the_clock_it_bridges() {
        assert_eq!(Clock::now(&Herald(Stopped)), stopped());
        assert_eq!(
            lunarlight_clock::Clock::now(&Lunarlight(Stopped)),
            stopped()
        );
        assert_eq!(Clock::now(&Herald(Lunarlight(Stopped))), stopped());
    }

    #[derive(Default)]
    struct Noted(Mutex<Vec<Duration>>);

    impl Noted {
        fn asked(&self) -> Vec<Duration> {
            self.0.lock().unwrap().clone()
        }

        fn note(&self, duration: Duration) -> std::future::Ready<()> {
            self.0.lock().unwrap().push(duration);
            std::future::ready(())
        }
    }

    impl Timer for Noted {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            self.note(duration)
        }
    }

    impl lunarlight_clock::Timer for Noted {
        fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
            self.note(duration)
        }
    }

    #[test]
    fn a_timer_waits_as_the_timer_it_bridges() {
        let heralds = Herald(Noted::default());
        pollster::block_on(Timer::sleep(&heralds, Duration::from_secs(30)));
        assert_eq!(heralds.0.asked(), [Duration::from_secs(30)]);
        let lunarlights = Lunarlight(Noted::default());
        pollster::block_on(lunarlight_clock::Timer::sleep(
            &lunarlights,
            Duration::from_secs(5),
        ));
        assert_eq!(lunarlights.0.asked(), [Duration::from_secs(5)]);
    }

    #[test]
    fn each_refusal_reads_as_a_sentence() {
        let said = [
            (
                Unbridged::Expiring {
                    name: "MINTED".to_owned(),
                },
                "the secret MINTED expires, and a Lunarlight secret holds no expiry",
            ),
            (
                Unbridged::Unnamed,
                "the secret has no name, and every herald secret has one",
            ),
            (
                Unbridged::Head,
                "the request is a HEAD, which herald does not send",
            ),
            (
                Unbridged::Addressed,
                "the request is held to the addresses it may connect to, which a herald request does not hold",
            ),
            (
                Unbridged::Bytes,
                "a value is bytes, which herald binds and reads none of",
            ),
            (
                Unbridged::Algorithm,
                "herald neither signs nor checks under the algorithm",
            ),
        ];
        for (refusal, sentence) in said {
            assert_eq!(refusal.to_string(), sentence);
        }
    }
}
