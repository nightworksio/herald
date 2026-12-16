use std::borrow::Cow;
use std::rc::Rc;

use herald_compose::{Artefact, Composed, Host as _, Hosting, asked_query, public_address, told};
use herald_config::{Files, Reach, Server, UNCONTAINED, Unread, Uses, Within, load_with};
use herald_flows::{Admission, Inbound};
use js_sys::{Array, Function, Promise, Uint8Array};
use lunarlight_store_durable_object::DurableObject;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use super::bindings::HostObject;
use super::host::JsHost;
use super::sessions::{JsSockets, JsTaker, JsTimer};
use super::{bytes, member, object, pair_array, pairs, strings, strings_of};
use crate::numbers::millis;

/// Whether `address` is on the public internet: what a host that resolves
/// names itself checks before it connects on others' behalf.
#[wasm_bindgen(js_name = publicAddress)]
pub fn public(address: &str) -> bool {
    public_address(address)
}

/// What the Durable Object answers a Worker's transaction with: the
/// statements `asked` run in `storage`, the object's `ctx.storage`, all or
/// none, as Lunarlight's Durable Object store runs them.
#[wasm_bindgen]
pub fn answer(storage: JsValue, asked: &JsValue) -> JsValue {
    DurableObject::new(storage).answer(asked)
}

use herald_config::CONFIG;

/// herald composed on a JavaScript host.
#[wasm_bindgen]
pub struct Herald {
    composed: Rc<Composed<'static, JsHost>>,
}

#[cfg(test)]
impl Herald {
    pub(crate) fn composed(&self) -> Rc<Composed<'static, JsHost>> {
        Rc::clone(&self.composed)
    }
}

/// The files a JS host gives a config: an object of texts by name, or a
/// function answering each name, and the directory it must lie in, with its
/// text, `null` where its links lead outside that directory, or nothing.
/// The function's `allowed` lists the directories its host lets
/// `[files] allowed` reach, or its `beside` names the config's own
/// directory where the host lists none, each every link followed, and its
/// `resolved` answers a directory with every link followed.
pub(super) struct Given<'a>(pub(super) &'a JsValue);

impl Files for Given<'_> {
    fn read(&self, name: &str, within: Within<'_>) -> Result<String, Unread> {
        let read = match self.0.dyn_ref::<Function>() {
            Some(reader) => {
                let within = match within {
                    Within::Beside => JsValue::UNDEFINED,
                    Within::Allowed(directory) => JsValue::from_str(directory),
                };
                reader
                    .call2(&JsValue::NULL, &JsValue::from_str(name), &within)
                    .unwrap_or(JsValue::UNDEFINED)
            }
            None => member(self.0, name),
        };
        if read.is_null() {
            return Err(Unread::Outside);
        }
        read.as_string().ok_or_else(|| {
            Unread::Failed(format!("{name} is not among the files herald was given"))
        })
    }

    fn read_inside(&self, _: &str) -> Result<String, String> {
        Err(UNCONTAINED.to_owned())
    }

    fn reach(&self) -> Reach {
        let Some(reader) = self.0.dyn_ref::<Function>() else {
            return Reach::Named;
        };
        let allowed = member(reader, "allowed");
        if Array::is_array(&allowed) {
            return Reach::Listed(strings_of(&allowed));
        }
        member(reader, "beside")
            .as_string()
            .map_or(Reach::Named, Reach::Beside)
    }

    fn resolved(&self, directory: &str) -> Option<String> {
        let reader = self.0.dyn_ref::<Function>()?;
        member(reader, "resolved")
            .dyn_ref::<Function>()?
            .call1(&JsValue::NULL, &JsValue::from_str(directory))
            .ok()?
            .as_string()
    }
}

/// The files `files` gives a config, on the host `host`, whose variables it
/// reads.
pub(super) struct Hosted<'a> {
    pub(super) files: Given<'a>,
    pub(super) host: &'a JsHost,
}

impl Files for Hosted<'_> {
    fn read(&self, name: &str, within: Within<'_>) -> Result<String, Unread> {
        self.files.read(name, within)
    }

    fn read_inside(&self, name: &str) -> Result<String, String> {
        self.files.read_inside(name)
    }

    fn reach(&self) -> Reach {
        self.files.reach()
    }

    fn resolved(&self, directory: &str) -> Option<String> {
        self.files.resolved(directory)
    }

    fn variable(&self, name: &str) -> Option<String> {
        self.host.var(name).map(Cow::into_owned)
    }
}

#[wasm_bindgen]
impl Herald {
    /// herald composed on `host` from the config `config`, each file it
    /// names read from `files`, an object of texts by name or a function
    /// answering each name and the directory it must lie in (none for the
    /// config's own) with its text, or `null` where its links lead outside
    /// that directory, serving as the host
    /// named `hosting`: `worker`, `deno` or `node`.
    ///
    /// # Errors
    ///
    /// Where the config has mistakes, or its store, a secret or a base URL
    /// cannot be reached, saying why.
    pub async fn compose(
        host: HostObject,
        config: String,
        files: JsValue,
        hosting: String,
    ) -> Result<Herald, JsError> {
        let hosting =
            Hosting::running(&hosting, Artefact::Module).map_err(|error| JsError::new(&error))?;
        let host = JsHost::new(host);
        let given = Hosted {
            files: Given(&files),
            host: &host,
        };
        let loaded = load_with(CONFIG, &config, &given, &herald_compose::kinds())
            .map_err(|errors| JsError::new(&errors.to_string()))?;
        let composed = Composed::new(host, loaded, hosting, Uses::Serves, hosting.name())
            .await
            .map_err(|error| JsError::new(&error.to_string()))?;
        Ok(Self {
            composed: Rc::new(composed),
        })
    }

    /// The answer to `request`, `{ method, path, query?, headers, body }`,
    /// its delivery admitted again where `again`: `{ status, kind, body,
    /// retryAfter?, headers, work?, refused?, said, wake }`, `headers` each
    /// other header as a `[name, value]` pair, `work` settling to what the
    /// work it leaves did, in words, `said` what a round it asked for did,
    /// and `wake` whether the host's alarm is to take the steps of the
    /// merge queues a webhook woke, by [`Herald::wake`] (ADR-0087).
    pub fn answer(&self, request: JsValue, again: bool) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let method = member(&request, "method").as_string().unwrap_or_default();
            let path = member(&request, "path").as_string().unwrap_or_default();
            let query = asked_query(member(&request, "query").as_string());
            let headers = pairs(&member(&request, "headers"));
            let headers: Vec<(&str, &str)> = headers
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            let body = bytes(&member(&request, "body"));
            let inbound = Inbound {
                method: &method,
                path: &path,
                query: query.as_deref(),
                headers: &headers,
                body: &body,
                peer: None,
            };
            let admission = if again {
                Admission::Again
            } else {
                Admission::Once
            };
            let answered = composed.answer(&inbound, admission).await;
            let work = answered.left.map_or(JsValue::UNDEFINED, |left| {
                let composed = Rc::clone(&composed);
                future_to_promise(async move {
                    let worked = told::worked(&composed.work(left).await);
                    Ok(strings(&composed.log().lines(worked)).into())
                })
                .into()
            });
            let reply = answered.reply;
            let refused = answered
                .refused
                .as_deref()
                .and_then(|reason| composed.log().written(&told::refused(reason)))
                .map_or(JsValue::UNDEFINED, JsValue::from);
            Ok(object(&[
                ("status", reply.status.into()),
                ("kind", reply.kind.into()),
                ("body", Uint8Array::from(reply.body.as_slice()).into()),
                (
                    "retryAfter",
                    reply.retry_after.map_or(JsValue::UNDEFINED, JsValue::from),
                ),
                ("headers", pair_array(&reply.headers).into()),
                ("work", work),
                ("refused", refused),
                ("said", strings(&composed.log().lines(answered.said)).into()),
                ("wake", answered.wake.into()),
            ]))
        })
    }

    /// The limits a host that serves herald keeps: `{ body, connections,
    /// read, held }`, the most bytes of a request's body that are read, how
    /// many connections are held at once, how many milliseconds a request's
    /// headers and then its body may take, and how many a connection is held
    /// at most (ADR-0014).
    #[must_use]
    pub fn limits(&self) -> JsValue {
        let server = &self.composed.config().server;
        let period = |every| millis(every).map_or(JsValue::UNDEFINED, JsValue::from);
        object(&[
            ("body", JsValue::from(server.body)),
            ("connections", JsValue::from(server.connections)),
            ("read", period(Server::READ)),
            ("held", period(Server::HELD)),
        ])
    }

    /// Where a host that serves herald listens: `{ hostname, port }` from
    /// `given`, the host's `HERALD_LISTEN`, where it is set, and otherwise
    /// from the config's `[server] listen`. An IPv6 hostname is unbracketed.
    ///
    /// # Errors
    ///
    /// `given` names no address and port.
    pub fn listen(&self, given: Option<String>) -> Result<JsValue, JsError> {
        let named = given.unwrap_or_else(|| self.composed.config().server.listen.clone());
        let address: std::net::SocketAddr = named.parse().map_err(|_| {
            JsError::new(&format!(
                "HERALD_LISTEN is {named}, which names no address and port"
            ))
        })?;
        Ok(object(&[
            ("hostname", JsValue::from(address.ip().to_string())),
            ("port", JsValue::from(address.port())),
        ]))
    }

    /// The periods the config asks rounds at, in milliseconds: `{ poll?,
    /// housekeep? }`.
    #[must_use]
    pub fn schedule(&self) -> JsValue {
        let schedule = self.composed.config().schedule;
        let period = |every: Option<jiff::SignedDuration>| {
            every
                .and_then(millis)
                .map_or(JsValue::UNDEFINED, JsValue::from)
        };
        object(&[
            ("poll", period(schedule.poll)),
            ("housekeep", period(schedule.housekeep)),
        ])
    }

    /// Every session the config's destinations hold, each WebSocket opened
    /// through Lunarlight's Workers egress within `[server] silence`, with
    /// `connect`, `cloudflare:sockets`' own, each command's work done here;
    /// settles once every session has stopped, and rejects where the egress
    /// cannot be made.
    pub fn hold(&self, connect: Function) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let config = composed.config();
            let silence = std::time::Duration::try_from(config.server.silence).unwrap_or_default();
            let sockets = JsSockets::under(config.session_domains(), silence, connect)
                .map_err(|unkept| JsValue::from_str(&unkept.to_string()))?;
            let taker = JsTaker {
                composed: Rc::clone(&composed),
            };
            composed.hold(&sockets, &taker, &JsTimer).await;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Every source polled, and then a merge round, settling to what each
    /// did, in words.
    pub fn poll(&self) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let swept = composed.poll().await;
            let stepped = composed.merge().await;
            let said = swept
                .iter()
                .flat_map(told::polled)
                .chain(stepped.iter().flat_map(told::stepped));
            Ok(strings(&composed.log().lines(said)).into())
        })
    }

    /// A merge round, settling to what it did, in words (ADR-0087).
    pub fn merge(&self) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let stepped = composed.merge().await;
            let said = composed.log().lines(stepped.iter().flat_map(told::stepped));
            Ok(strings(&said).into())
        })
    }

    /// The steps of the merge queues webhooks woke, as the host's alarm
    /// takes them, settling to what it did, in words (ADR-0087).
    pub fn wake(&self) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let stepped = composed.wake().await;
            let said = composed.log().lines(stepped.iter().flat_map(told::stepped));
            Ok(strings(&said).into())
        })
    }

    /// The store's housekeeping done, and the keys read longest ago
    /// forgotten, settling to what it did, in words.
    pub fn housekeep(&self) -> Promise {
        let composed = Rc::clone(&self.composed);
        future_to_promise(async move {
            let kept = told::kept(&composed.housekeep().await);
            Ok(strings(&composed.log().lines(kept)).into())
        })
    }
}
