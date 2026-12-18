use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use herald_compose::{Host, KvAt, Reaching, SqlAt, plain, unbound};
use herald_ports::{Base, Binding, Outbound, Unstreamed};
use jiff::SignedDuration;
use lunarlight_clock::DynTimer;
use lunarlight_llm::DynInfer;
use lunarlight_llm_workers::WorkersAi;
use lunarlight_socket::DynDialer;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast as _, JsValue};

use super::bindings::HostObject;
use super::crypto::WorkerCrypto;
use super::ports::{DenoStore, JsClock, JsDatabase, JsHttp, JsSecrets, deno_store};
use super::sessions::JsTimer;
use super::streams::JsStreams;
use super::{entries, error_message, object, settled};
use crate::numbers::millis;

/// A JavaScript host, as herald composes over it.
pub(crate) struct JsHost {
    host: SendWrapper<HostObject>,
    vars: BTreeMap<String, String>,
    secrets: JsSecrets,
    crypto: WorkerCrypto,
}

impl JsHost {
    /// The host `host`, its variables read once.
    pub(crate) fn new(host: HostObject) -> Self {
        let vars = entries(&host.vars()).into_iter().collect();
        let host = SendWrapper::new(host);
        Self {
            secrets: JsSecrets { host: host.clone() },
            host,
            vars,
            crypto: WorkerCrypto::default(),
        }
    }
}

/// `duration` in milliseconds, or undefined where no JavaScript number holds
/// it exactly, which leaves the host's own default.
fn waited(duration: SignedDuration) -> JsValue {
    millis(duration).map_or(JsValue::UNDEFINED, JsValue::from)
}

pub(super) fn sql_at(at: SqlAt<'_>) -> JsValue {
    match at {
        SqlAt::Sqlite { file, busy } => object(&[
            ("kind", "sqlite".into()),
            ("file", file.display().to_string().into()),
            ("busy", waited(busy)),
        ]),
        SqlAt::Postgres {
            url,
            connect,
            statement,
            answer,
        } => object(&[
            ("kind", "postgres".into()),
            ("url", url.expose().into()),
            ("connect", waited(connect)),
            ("statement", waited(statement)),
            ("answer", waited(answer)),
        ]),
        SqlAt::D1(binding) => object(&[("kind", "d1".into()), ("binding", binding.into())]),
        SqlAt::DurableObject {
            binding,
            object: name,
        } => object(&[
            ("kind", "durable-object".into()),
            ("binding", binding.into()),
            ("object", name.into()),
        ]),
    }
}

fn kv_at(at: KvAt<'_>) -> JsValue {
    match at {
        KvAt::DenoKv(path) => object(&[
            ("kind", "deno-kv".into()),
            ("path", path.map_or(JsValue::UNDEFINED, JsValue::from_str)),
        ]),
        KvAt::FastlyKv { store, .. } => {
            object(&[("kind", "fastly-kv".into()), ("store", store.into())])
        }
    }
}

impl Host for JsHost {
    type Http = JsHttp;
    type Secrets = JsSecrets;
    type Clock = JsClock;
    type Signer = WorkerCrypto;
    type Verifier = WorkerCrypto;
    type Sql = JsDatabase;
    type Kv = DenoStore;

    fn connect(&self, base: Base<'_>, outbound: &Outbound) -> Result<JsHttp, String> {
        plain(outbound, "this JavaScript host")?;
        Reaching::of(base).map(|reaching| JsHttp {
            host: self.host.clone(),
            reaching,
            timeout: crate::numbers::millis(outbound.total).unwrap_or(f64::MAX),
            body: outbound.body,
        })
    }

    fn streams(&self, outbound: &Outbound) -> Result<Box<dyn DynDialer + Send>, String> {
        let opener = self.host.streams();
        if opener.is_undefined() || opener.is_null() {
            return Ok(Box::new(Unstreamed));
        }
        Ok(Box::new(JsStreams {
            opener: SendWrapper::new(opener.unchecked_into()),
            timeout: millis(outbound.total).unwrap_or(f64::MAX),
        }))
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        self.vars
            .get(name)
            .filter(|value| !value.is_empty())
            .map(|value| Cow::Borrowed(value.as_str()))
    }

    fn secrets(&self) -> &JsSecrets {
        &self.secrets
    }

    fn clock(&self) -> &JsClock {
        &JsClock
    }

    fn nonce(&self) -> String {
        format!("{:016x}", js_sys::Math::random().to_bits())
    }

    fn timer(&self) -> Option<Arc<dyn DynTimer + Send + Sync>> {
        Some(Arc::new(JsTimer))
    }

    fn signer(&self) -> &WorkerCrypto {
        &self.crypto
    }

    fn pauser(&self) -> Option<&dyn DynTimer> {
        Some(&JsTimer)
    }

    fn verifier(&self) -> &WorkerCrypto {
        &self.crypto
    }

    async fn sql(&self, at: SqlAt<'_>) -> Result<JsDatabase, String> {
        let opened = settled(self.host.sql(&sql_at(at))).await?;
        Ok(JsDatabase::opened(opened, at))
    }

    async fn kv(&self, at: KvAt<'_>) -> Result<DenoStore, String> {
        Ok(deno_store(settled(self.host.kv(&kv_at(at))).await?))
    }

    fn inference(&self, binding: Binding<'_>) -> Result<Arc<dyn DynInfer + Send>, String> {
        let Binding::WorkersAi(name) = binding else {
            return Err(unbound(binding));
        };
        let ai = self.host.ai(name).map_err(|error| error_message(&error))?;
        Ok(Arc::new(WorkersAi::new(ai)))
    }
}
