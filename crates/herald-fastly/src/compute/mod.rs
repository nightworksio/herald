//! The service: one request answered, then the work it left.

mod host;
mod http;
mod kv;
#[cfg(test)]
mod tests;

use std::io::Read as _;

use fastly::{Request, Response};
use herald_app::{Application, Composing, HostRequest, Lazily, Reached};
use herald_compose::{Composed, Host as _, Hosting, Log, Told, told};
use herald_config::{CONFIG, Config, Uses, load};
use herald_crypto::SystemRandom;
use herald_flows::Admission;
use host::{FastlyHost, STORE};
use send_wrapper::SendWrapper;

#[expect(
    clippy::print_stderr,
    reason = "the host keeps what a component writes to standard error as its log"
)]
fn log_lines(log: &Log, told: impl IntoIterator<Item = Told>) {
    for line in log.lines(told) {
        eprintln!("{line}");
    }
}

/// What `request` asks, its body read no further than one byte past `most`,
/// and whether the body was read.
fn asked(mut request: Request, most: usize) -> (HostRequest, bool) {
    let method = request.get_method_str().to_owned();
    let target = request.get_url().path().to_owned()
        + &request
            .get_query_str()
            .map_or_else(String::new, |query| format!("?{query}"));
    let headers = request
        .get_headers()
        .filter_map(|(name, value)| {
            Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
        })
        .collect();
    let mut body = Vec::new();
    let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    let read = request.take_body().take(limit).read_to_end(&mut body);
    let asked = HostRequest {
        method,
        target,
        headers,
        body,
        peer: None,
        admission: Admission::Once,
    };
    (asked, read.is_ok())
}

/// The config the Config Store of `host` holds.
fn configured(host: &FastlyHost) -> Result<Config, String> {
    let text = host
        .item(CONFIG)
        .ok_or_else(|| format!("{CONFIG} is not in the Config Store {STORE}"))?;
    let read = |name: &str| {
        host.item(name)
            .ok_or_else(|| format!("{name} is not in the Config Store {STORE}"))
    };
    load(CONFIG, &text, &read, &herald_compose::kinds()).map_err(|errors| errors.to_string())
}

/// herald as the service composes it, from the config it read.
struct Service {
    config: Config,
}

impl Composing for Service {
    type Host = FastlyHost;

    async fn composed(&self) -> Result<Composed<'static, FastlyHost>, String> {
        let hosting = Hosting::Fastly;
        let composing = Composed::new(
            FastlyHost::new(),
            self.config.clone(),
            hosting,
            Uses::Serves,
            hosting.name(),
        );
        SendWrapper::new(composing)
            .await
            .map_err(|error| error.to_string())
    }
}

/// herald's application over `config`.
fn application(config: &Config) -> Result<Application<Lazily<Service>>, String> {
    let engine = Lazily::new(Service {
        config: config.clone(),
    });
    Application::new(config, engine, false, SystemRandom).map_err(|error| error.to_string())
}

/// Sends the response of `reached` to the client.
fn send(reached: &mut Reached) {
    let (parts, body) = std::mem::take(&mut reached.response).into_parts();
    let mut response = Response::from_status(parts.status.as_u16());
    for (name, value) in &parts.headers {
        response.append_header(name.as_str(), value.as_bytes());
    }
    response.set_body(body);
    response.send_to_client();
}

/// Answers the client's request, then does the work it leaves.
pub(crate) fn serve() {
    let request = Request::from_client();
    let host = FastlyHost::new();
    let unconfigured = Log::unconfigured(|name| host.var(name), *host.clock());
    let app = match configured(&host).and_then(|config| application(&config)) {
        Ok(app) => app,
        Err(why) => {
            let mut reached = Reached::unstarted(&why);
            log_lines(&unconfigured, reached.told());
            send(&mut reached);
            return;
        }
    };
    let (asked, whole) = asked(request, app.most_body());
    let mut reached = pollster::block_on(async {
        if whole {
            app.reach(asked).await
        } else {
            app.broken(asked).await
        }
    });
    let composed = app.engine().composed();
    let log = composed
        .as_ref()
        .map_or(&unconfigured, |composed| composed.log());
    log_lines(log, reached.told());
    send(&mut reached);
    if let Some((composed, left)) = composed.zip(reached.left) {
        let worked = pollster::block_on(composed.work(left));
        log_lines(composed.log(), told::worked(&worked));
    }
}
