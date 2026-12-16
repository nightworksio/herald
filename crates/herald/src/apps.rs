//! The HTTP API's apps from the CLI (ADR-0003, ADR-0007): a new token for
//! an app, and an app's event announced to the routes the app may announce
//! to.

use std::collections::BTreeMap;
use std::io::Write;

use herald_config::{App, Config};
use herald_core::{Event, Lines, Printed, RouteId, SourceName, digest};
use herald_environment::SystemClock;
use lunarlight_clock::Clock as _;
use tokio::io::{AsyncRead, AsyncReadExt as _};

use super::output::{Logged, say};
use super::{Connect, DONE, Routed, STOPPED, announcing};

/// An app's event to announce, as the CLI names it.
pub(crate) struct Written<'a> {
    /// The app the event is of.
    pub(crate) app: &'a str,
    /// The file the event is read from, or `-` for standard input.
    pub(crate) event: &'a str,
    /// Whether to print the requests and send nothing.
    pub(crate) dry_run: bool,
    /// How private the operator said the output is.
    pub(crate) printed: Printed,
}

/// A new token for `app` printed once, with the line herald.toml keeps for
/// it, or why none could be made.
pub(crate) fn token(
    app: &str,
    token: Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let Some(token) = token else {
        say(
            err,
            "the system's random generator failed, so no token was made",
        );
        return STOPPED;
    };
    say(out, &format!("The app {app}'s token: {token}"));
    say(
        out,
        &format!(
            "Give it to the app as its bearer token, and keep its hash in herald.toml under [apps.{app}]:"
        ),
    );
    say(out, &format!("tokens = [\"sha256:{}\"]", digest(&token)));
    say(
        out,
        "herald prints the token only this once, and keeps nothing but its hash.",
    );
    DONE
}

/// The event `written` names announced to every route its app may announce
/// to that takes it, or refused where no such route takes it.
pub(crate) async fn announcing_event(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    written: Written<'_>,
    out: &mut Logged<'_>,
) -> Result<u8, Lines> {
    let app = written.app;
    let bytes = read(written.event, &mut tokio::io::stdin()).await?;
    let (named, event, _) = checked(config, app, &bytes, SystemClock.now())?;
    let source = SourceName::new(app);
    let routed = Routed {
        sources: &[&source],
        within: Some(&named.routes),
        event: &event,
    };
    let said = (written.dry_run, written.printed);
    announcing(config, vars, connect, routed, said, out).await
}

/// The event of the app `app` that `bytes` hold, read at `now`, with the
/// app and the routes it may announce to that take it, checked as the HTTP
/// API checks it: against its kind, the app's projects and those routes,
/// one of which must take it, each naming a person it mentions that it can
/// (ADR-0015, ADR-0121, ADR-0115); or why not.
pub(crate) fn checked<'c>(
    config: &'c Config,
    app: &str,
    bytes: &[u8],
    now: jiff::Timestamp,
) -> Result<(&'c App, Event, Vec<RouteId>), String> {
    let Some(named) = config.apps.get(app) else {
        return Err(format!(
            "no app in the config is named \"{app}\"; add [apps.{app}]"
        ));
    };
    let event = herald_sources_app::event(app, bytes, now, &config.kinds)
        .map_err(|unread| unread.to_string())?;
    if !named.announces(event.project()) {
        return Err(format!(
            "the app \"{app}\" may not announce the project \"{}\"; add it to [apps.{app}] projects",
            event.project()
        ));
    }
    let routes = herald_flows::app_routes(config, (app, named), &event);
    if let Some(why) = herald_flows::unmentioned(config, &routes, &event) {
        return Err(why);
    }
    let taking: Vec<RouteId> = routes
        .into_iter()
        .filter(|(_, takes)| *takes)
        .map(|(route, _)| route.clone())
        .collect();
    if taking.is_empty() {
        return Err(herald_flows::unrouted_reason(app));
    }
    Ok((named, event, taking))
}

/// The bytes of the event file `event` names, or of `stdin` when it is `-`.
pub(crate) async fn read(
    event: &str,
    stdin: &mut (dyn AsyncRead + Send + Unpin),
) -> Result<Vec<u8>, String> {
    if event == "-" {
        let mut bytes = Vec::new();
        stdin
            .read_to_end(&mut bytes)
            .await
            .map_err(|error| format!("standard input could not be read: {error}"))?;
        Ok(bytes)
    } else {
        tokio::fs::read(event)
            .await
            .map_err(|error| format!("{event} could not be read: {error}"))
    }
}
