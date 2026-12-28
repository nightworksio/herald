//! `herald server`: the config's store and keys, served over HTTP until
//! the run is stopped (ADR-0014).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;

use herald_compose::{Host, Hosting, ServingOn, Through, Told, told};
use herald_config::{Config, Uses};
use herald_core::Lines;
use herald_flows::ROUND_SECRET;
use herald_native::{NativeSockets, TokioTimer};
use herald_ports::{Keyring, Store};
use herald_server::{Heard, HostTimers, Limits, serve};
use lunarlight_secret::Secret;
use send_wrapper::SendWrapper;

use super::output::Logged;
use super::stores::composed;
use super::{Connect, DONE, LISTEN, worded};

/// A server's work, done on the one thread that started it: its listener,
/// its connections and what it says are that thread's alone.
struct Listening<'a, 'o, F>(SendWrapper<Listens<'a, 'o, F>>);

/// What a server listens with, and what it says of what it hears.
struct Listens<'a, 'o, F> {
    sockets: NativeSockets,
    listener: tokio::net::TcpListener,
    timers: Option<HostTimers<'a>>,
    secret: Option<Secret<String>>,
    out: RefCell<&'a mut Logged<'o>>,
    stop: F,
}

impl<H: Host, F: Future<Output = Result<(), String>>> Through<H> for Listening<'_, '_, F> {
    type Done = Result<u8, Lines>;

    fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> impl Future<Output = Self::Done> + Send {
        SendWrapper::new(self.0.take().serving::<H, S, K>(serving))
    }
}

impl<F: Future<Output = Result<(), String>>> Listens<'_, '_, F> {
    /// The server, until the run is stopped.
    async fn serving<H: Host, S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
    ) -> Result<u8, Lines> {
        let config = serving.config;
        let server = &config.server;
        let period = |every: Option<jiff::SignedDuration>| {
            every.and_then(|every| std::time::Duration::try_from(every).ok())
        };
        let limits = Limits {
            jobs: server.jobs,
            queue: server.queue,
            connections: server.connections,
            poll: period(config.schedule.poll),
            housekeep: period(config.schedule.housekeep),
            keys: period(Some(server.keys_refreshed)).unwrap_or_default(),
            read: period(Some(server.read)).unwrap_or_default(),
            held: period(Some(server.held)).unwrap_or_default(),
            accept_pause: period(Some(server.accept_pause)).unwrap_or_default(),
            timers: self.timers,
            secret: self.secret.as_ref(),
        };
        let out = &self.out;
        let heard = |heard: Heard| out.borrow_mut().all(heard_lines(heard));
        let unheard = RefCell::new(None);
        let stop = async {
            if let Err(why) = self.stop.await {
                *unheard.borrow_mut() = Some(why);
            }
        };
        serve(serving, self.listener, &self.sockets, limits, &heard, stop)
            .await
            .map_err(|error| error.to_string())?;
        unheard
            .into_inner()
            .map_or(Ok(DONE), |why| Err(Lines::from(why)))
    }
}

/// The host `herald server` serves as: an Azure Functions custom handler
/// where Azure names its port, and else a server of its own.
pub(crate) fn hosting(vars: &BTreeMap<String, String>) -> Hosting {
    if vars.get(AZURE_PORT).is_some_and(|port| !port.is_empty()) {
        Hosting::Azure
    } else {
        Hosting::Server
    }
}

/// Where Azure Functions tells a custom handler to listen.
pub(crate) const AZURE_PORT: &str = "FUNCTIONS_CUSTOMHANDLER_PORT";
/// The app setting that overrides `host.json`'s HTTP route prefix.
const AZURE_PREFIX: &str = "AzureFunctionsJobHost__extensions__http__routePrefix";
/// The file Azure Functions reads its HTTP route prefix from.
const AZURE_HOST: &str = "host.json";
/// The route prefix Azure Functions serves HTTP under where nothing sets
/// one.
const AZURE_DEFAULT_PREFIX: &str = "api";

/// The prefix Azure Functions serves outside HTTP under: the app setting,
/// else `host`'s `extensions.http.routePrefix`, else Azure's own default.
pub(crate) fn azure_prefix(vars: &BTreeMap<String, String>, host: Option<&str>) -> String {
    if let Some(prefix) = vars.get(AZURE_PREFIX) {
        return prefix.trim_matches('/').to_owned();
    }
    host.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .and_then(|host| {
            host.pointer("/extensions/http/routePrefix")
                .and_then(serde_json::Value::as_str)
                .map(|prefix| prefix.trim_matches('/').to_owned())
        })
        .unwrap_or_else(|| AZURE_DEFAULT_PREFIX.to_owned())
}

/// Where Azure Functions' timer triggers ask for rounds, by the functions
/// `deploy/azure` names, with outside HTTP under `prefix`; none where the
/// prefix is empty, as a request from outside could then reach them.
pub(crate) fn timers(prefix: &str) -> Option<HostTimers<'_>> {
    (!prefix.is_empty()).then_some(HostTimers {
        poll: "/poll",
        housekeep: "/housekeep",
        reply: r#"{"Outputs":{},"Logs":[],"ReturnValue":null}"#,
        prefix,
    })
}

/// What a server says of what it heard.
pub(crate) fn heard_lines(heard: Heard) -> Vec<Told> {
    match heard {
        Heard::Listening(address) => vec![Told::info(format!("herald serves on {address}"))],
        Heard::Worked(worked) => told::worked(&worked),
        Heard::Unworked(job, released) => vec![told::unworked(&job, &released)],
        Heard::Polled(swept) => swept.iter().flat_map(told::polled).collect(),
        Heard::Stepped(read) => read.iter().flat_map(told::stepped).collect(),
        Heard::Kept(kept) => told::kept(&kept),
        Heard::Unaccepted(reason) => vec![Told::warn(format!(
            "a connection could not be taken: {reason}"
        ))],
        Heard::Refused(reason) => vec![told::refused(&reason)],
        Heard::Session { destination, said } => {
            vec![Told::info(format!("{}: {said}", destination.as_str()))]
        }
    }
}

pub(crate) async fn serving(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    listen: Option<&str>,
    out: &mut Logged<'_>,
    stop: impl Future<Output = Result<(), String>>,
) -> Result<u8, Lines> {
    let azure = vars
        .get(AZURE_PORT)
        .filter(|port| !port.is_empty())
        .map(|port| format!("127.0.0.1:{port}"));
    let prefix = match azure {
        Some(_) => {
            let host = tokio::fs::read_to_string(AZURE_HOST).await.ok();
            Some(azure_prefix(vars, host.as_deref()))
        }
        None => None,
    };
    let timers = prefix.as_deref().and_then(timers);
    let secret = vars
        .get(ROUND_SECRET)
        .filter(|value| !value.is_empty())
        .map(|value| Secret::named(ROUND_SECRET, value.clone()));
    let address = listen
        .map(ToOwned::to_owned)
        .or_else(|| vars.get(LISTEN).filter(|value| !value.is_empty()).cloned())
        .or(azure)
        .unwrap_or_else(|| config.server.listen.clone());
    let hosting = hosting(vars);
    let composed = composed(config, vars, connect, hosting, Uses::Serves, hosting.name()).await?;
    let silence = std::time::Duration::try_from(config.server.silence).unwrap_or_default();
    let sockets = worded(NativeSockets::under(config.session_domains(), silence))?;
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .map_err(|error| format!("herald could not listen on {address}: {error}"))?;
    let listening = Listening(SendWrapper::new(Listens {
        sockets,
        listener,
        timers,
        secret,
        out: RefCell::new(out),
        stop,
    }));
    composed.serve(listening, &TokioTimer).await
}
