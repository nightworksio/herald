use std::future::Future;

use herald_compose::{Reaching, SqlAt};
use herald_ports::{Asking as _, BYTES, Infer, unbytes};
use jiff::Timestamp;
use js_sys::{Array, BigInt, Uint8Array};
use lunarlight_clock::Clock;
use lunarlight_http::{Headers, Http, HttpError, Request, Response, TooLong, UnansweredKind};
use lunarlight_llm::{Error, Inference};
use lunarlight_secret::{Secret, SecretError, Secrets};
use lunarlight_store::{Answer, Dialect, Sql, Statement, StoreError, Value};
use lunarlight_store_d1::D1;
use lunarlight_store_deno_kv::DenoKv;
use lunarlight_store_durable_object::{DurableObject, Reached};
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast as _, JsValue};

use super::bindings::{AiObject, HostObject, SqlObject};
use super::{bytes, member, object, pairs, resolved, settled};
use crate::numbers::{count, integer, number};

/// `Http` through the host's `fetch`, reaching what one base may.
#[derive(Clone)]
pub(crate) struct JsHttp {
    pub(crate) host: SendWrapper<HostObject>,
    pub(crate) reaching: Reaching,
    pub(crate) timeout: f64,
    pub(crate) body: usize,
}

impl Http for JsHttp {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let host = self.host.clone();
        let reaching = self.reaching.clone();
        let timeout = self.timeout;
        let request = request.within(self.body);
        SendWrapper::new(async move {
            if let Some(unsent) = request.unsent() {
                return Err(unsent);
            }
            let url = reaching.admitted(&request.url)?;
            let headers: Array = request
                .headers
                .iter()
                .map(|(name, value)| {
                    Array::of2(
                        &JsValue::from_str(name),
                        &JsValue::from_str(&value.expose()),
                    )
                })
                .collect();
            let most = u32::try_from(request.reads()).map_or(f64::from(u32::MAX), f64::from);
            let asked = object(&[
                ("method", request.method.as_str().into()),
                ("url", url.expose_href().into()),
                ("headers", headers.into()),
                ("body", Uint8Array::from(request.body.as_slice()).into()),
                ("most", most.into()),
                ("public", reaching.public().into()),
                ("timeout", timeout.into()),
            ]);
            let broken = |why: String| HttpError::new(UnansweredKind::Broken, &request.url, why);
            let answered = settled(host.fetch(&asked)).await.map_err(broken)?;
            let status = member(&answered, "status")
                .as_f64()
                .and_then(count)
                .and_then(|status| u16::try_from(status).ok())
                .ok_or_else(|| broken("the host answered with no status".to_owned()))?;
            let headers = Headers::received(pairs(&member(&answered, "headers")));
            if member(&answered, "larger").is_truthy() {
                return Ok(Response {
                    status,
                    headers,
                    body: None,
                    most: request.reads(),
                });
            }
            let body = bytes(&member(&answered, "body"));
            Ok(Response::new(status, headers, body).within(request.reads()))
        })
    }
}

/// What a Worker's Workers AI binding says of an inference that carries no
/// inputs, which it runs a model on.
const UNINPUT: &str = "the Workers AI binding is handed a model's inputs alone";

/// The models a Worker's Workers AI binding runs (ADR-0059).
pub(crate) struct JsAi(pub(crate) SendWrapper<AiObject>);

impl std::fmt::Debug for JsAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JsAi")
    }
}

impl Infer for JsAi {
    fn infer(&self, inference: &Inference) -> impl Future<Output = Result<Vec<u8>, Error>> + Send {
        let ai = self.0.clone();
        let inputs = inference.inputs().map(ToString::to_string);
        let most = inference.read_within().most_answer();
        SendWrapper::new(async move {
            let failed = |said: &str| inference.failed(said);
            let inputs = inputs.ok_or_else(|| failed(UNINPUT))?;
            let inputs = js_sys::JSON::parse(&inputs)
                .map_err(|error| failed(&super::error_message(&error)))?;
            let ran = settled(ai.run(inference.model(), &inputs))
                .await
                .map_err(|said| failed(&said))?;
            let answered = js_sys::JSON::stringify(&ran)
                .map(String::from)
                .map_err(|error| failed(&super::error_message(&error)))?;
            if answered.len() > most {
                return Err(TooLong::new(most).into());
            }
            Ok(answered.into_bytes())
        })
    }
}

/// The host's secrets.
pub(crate) struct JsSecrets {
    pub(crate) host: SendWrapper<HostObject>,
}

impl Secrets for JsSecrets {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        let host = self.host.clone();
        let name = name.to_owned();
        SendWrapper::new(async move {
            let missing = || SecretError::Missing { name: name.clone() };
            let value = host.secret(&name).map_err(|_| missing())?;
            let value = resolved(value).await.map_err(|_| missing())?;
            value
                .as_string()
                .filter(|value| !value.is_empty())
                .map(|value| Secret::named(name.clone(), value))
                .ok_or_else(missing)
        })
    }
}

/// The host's clock.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct JsClock;

impl Clock for JsClock {
    fn now(&self) -> Timestamp {
        integer(js_sys::Date::now())
            .and_then(|millis| Timestamp::from_millisecond(millis).ok())
            .unwrap_or(Timestamp::UNIX_EPOCH)
    }
}

/// A database the host offers, speaking the dialect it was opened as.
pub(crate) struct JsSql {
    pub(crate) sql: SendWrapper<SqlObject>,
    pub(crate) dialect: Dialect,
}

fn bound(value: &Value) -> JsValue {
    match value {
        Value::Null => JsValue::NULL,
        Value::Integer(whole) => {
            number(*whole).map_or_else(|| BigInt::from(*whole).into(), JsValue::from)
        }
        Value::Text(text) => JsValue::from_str(text),
        Value::Bytes(bytes) => Uint8Array::from(bytes.as_slice()).into(),
    }
}

fn read(value: &JsValue) -> Value {
    if let Some(text) = value.as_string() {
        Value::Text(text)
    } else if let Some(whole) = value.as_f64().and_then(integer) {
        Value::Integer(whole)
    } else if let Some(big) = value.dyn_ref::<BigInt>() {
        i64::try_from(big.clone()).map_or(Value::Null, Value::Integer)
    } else {
        Value::Null
    }
}

impl Sql for JsSql {
    fn dialect(&self) -> Dialect {
        self.dialect
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let sql = self.sql.clone();
        SendWrapper::new(async move {
            let sent: Array = statements
                .iter()
                .map(|statement| {
                    let params: Array = statement.params.iter().map(bound).collect();
                    object(&[
                        ("sql", statement.sql.as_str().into()),
                        ("params", params.into()),
                    ])
                })
                .collect();
            let answered = settled(sql.transaction(&sent))
                .await
                .map_err(StoreError::unavailable)?;
            Ok(Array::from(&answered)
                .iter()
                .map(|changed| Answer {
                    rows: Array::from(&member(&changed, "rows"))
                        .iter()
                        .map(|row| Array::from(&row).iter().map(|value| read(&value)).collect())
                        .collect(),
                    changed: member(&changed, "changed")
                        .as_f64()
                        .and_then(count)
                        .unwrap_or_default(),
                })
                .collect())
        })
    }
}

/// A database the host offers: a D1 binding through Lunarlight's D1 store,
/// a Durable Object's storage through Lunarlight's Durable Object store,
/// and any other through its own `transaction(statements)`.
pub(crate) enum JsDatabase {
    /// A database offering `transaction(statements)`.
    Host(JsSql),
    /// A D1 binding, offering `prepare` and `batch`.
    D1(D1),
    /// A Durable Object's own SQLite storage, in the object.
    Object(DurableObject),
    /// A Durable Object's SQLite storage, from the Worker, through a stub
    /// of the object.
    Reached(Reached),
}

impl JsDatabase {
    /// The database `opened`, as the host handed it for `at`: a D1 binding
    /// where `at` is one; for a Durable Object, `{ storage }` in the object
    /// and `{ namespace }`, its binding, in the Worker; and else one
    /// speaking `at`'s dialect.
    pub(crate) fn opened(opened: JsValue, at: SqlAt<'_>) -> Self {
        match at {
            SqlAt::D1(_) => Self::D1(D1::new(opened)),
            SqlAt::DurableObject { object, .. } => {
                let storage = member(&opened, "storage");
                if storage.is_undefined() {
                    Self::Reached(Reached::new(member(&opened, "namespace"), object))
                } else {
                    Self::Object(DurableObject::new(storage))
                }
            }
            SqlAt::Sqlite { .. } | SqlAt::Postgres { .. } => Self::Host(JsSql {
                sql: SendWrapper::new(opened.unchecked_into()),
                dialect: at.dialect(),
            }),
        }
    }
}

impl Sql for JsDatabase {
    fn dialect(&self) -> Dialect {
        match self {
            Self::Host(sql) => sql.dialect(),
            Self::D1(d1) => d1.dialect(),
            Self::Object(object) => object.dialect(),
            Self::Reached(reached) => reached.dialect(),
        }
    }

    async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        let answers = match self {
            Self::Host(sql) => return sql.transaction(statements).await,
            Self::D1(d1) => d1.transaction(statements).await?,
            Self::Object(object) => object.transaction(statements).await?,
            Self::Reached(reached) => reached.transaction(statements).await?,
        };
        unbytes(answers, BYTES)
    }
}

/// A Deno KV store the host offers, kept by Lunarlight's Deno KV store.
pub(crate) type DenoStore = DenoKv;

/// The Deno KV store `opened`, as the host handed it.
pub(crate) fn deno_store(opened: JsValue) -> DenoStore {
    DenoKv::new(opened)
}
