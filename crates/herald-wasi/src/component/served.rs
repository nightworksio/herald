use std::borrow::Cow;
use std::sync::Arc;

use herald_app::{Application, Composing, Lazily, Reached};
use herald_compose::{Artefact, Composed, Host as _, Hosting, Left, Log, Told, told};
use herald_config::{CONFIG, Config, Uses, load};
use herald_crypto::SystemRandom;
use herald_environment::SystemClock;
use send_wrapper::SendWrapper;

use super::host::{HELD, WasiHost};

/// The host named where `HERALD_HOST` is unset.
const HOST: &str = "wasi";
/// The variable naming the config file, where it is not [`CONFIG`].
const CONFIG_VAR: &str = "HERALD_CONFIG";
/// The variable naming the host the component runs on.
const HOST_VAR: &str = "HERALD_HOST";

/// The component's host, over its environment and what else holds herald's
/// variables.
fn host() -> WasiHost {
    WasiHost::new(std::env::vars(), HELD)
}

/// The config at `path`, and the files it names.
fn configured(path: &str) -> Result<Config, String> {
    let read =
        |name: &str| std::fs::read_to_string(name).map_err(|error| format!("{name}: {error}"));
    let text = read(path)?;
    load(path, &text, &read, &herald_compose::kinds()).map_err(|errors| errors.to_string())
}

/// herald as the component composes it, from the config it read.
pub(super) struct Component {
    config: Config,
    hosting: Hosting,
}

impl Composing for Component {
    type Host = WasiHost;

    async fn composed(&self) -> Result<Composed<'static, WasiHost>, String> {
        let (config, hosting) = (self.config.clone(), self.hosting);
        let composing = Composed::new(host(), config, hosting, Uses::Serves, hosting.name());
        SendWrapper::new(composing)
            .await
            .map_err(|error| error.to_string())
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the host keeps what a component writes to standard error as its log"
)]
fn log_lines(log: &Log, told: impl IntoIterator<Item = Told>) {
    for line in log.lines(told) {
        eprintln!("{line}");
    }
}

/// herald's application, over the config the component read.
pub(super) struct Started {
    app: Application<Lazily<Component>>,
}

impl Started {
    /// herald's application, or why it could not start.
    pub(super) fn new() -> Result<Self, String> {
        let host = host();
        let path = host
            .var(CONFIG_VAR)
            .map_or_else(|| CONFIG.to_owned(), Cow::into_owned);
        let hosting = Hosting::running(
            host.var(HOST_VAR).as_deref().unwrap_or(HOST),
            Artefact::Component,
        )?;
        let config = configured(&path)?;
        let engine = Lazily::new(Component {
            config: config.clone(),
            hosting,
        });
        let app = Application::new(&config, engine, false, SystemRandom)
            .map_err(|error| error.to_string())?;
        Ok(Self { app })
    }

    /// herald's application.
    pub(super) const fn app(&self) -> &Application<Lazily<Component>> {
        &self.app
    }

    fn composed(&self) -> Option<Arc<Composed<'static, WasiHost>>> {
        self.app.engine().composed()
    }

    /// What `reached` holds for the log, written.
    pub(super) fn logged(&self, reached: &Reached) {
        match self.composed() {
            Some(composed) => log_lines(composed.log(), reached.told()),
            None => log_lines(&unconfigured(), reached.told()),
        }
    }

    /// The work a request left, done.
    pub(super) async fn worked(&self, left: Left) {
        if let Some(composed) = self.composed() {
            log_lines(composed.log(), told::worked(&composed.work(left).await));
        }
    }
}

/// The log of a component with no config to say how it is written.
fn unconfigured() -> Log {
    let host = host();
    Log::unconfigured(|name| host.var(name), SystemClock)
}

/// What a request is answered where herald could not start for `why`, the
/// reason logged.
pub(super) fn unstarted(why: &str) -> Reached {
    let reached = Reached::unstarted(why);
    log_lines(&unconfigured(), reached.told());
    reached
}
