//! `herald preview`: each route's templates rendered as its destination
//! would show them, reading no secret and sending nothing (ADR-0095).

use std::collections::BTreeMap;
use std::io::{Read, Write};

use herald_compose::preview;
use herald_config::{Config, Sample};
use herald_core::{Event, Kind, Lines, RouteId};
use herald_flows::{
    Previewed, Sampling, preview_delivered, preview_delivered_group, preview_samples,
};
use serde_json::{Value, json};

mod event;

use event::EventFile;

use super::cli::{PreviewFormat, RunForge};
use super::output::{said, say, say_json};
use super::{Connect, DONE, MISTAKEN, STOPPED};

/// The flags `herald preview` takes.
#[derive(Debug, clap::Args)]
pub(crate) struct Flags {
    /// Only this route.
    #[arg(long)]
    pub(crate) route: Option<String>,
    /// Only this kind's samples.
    #[arg(long, conflicts_with = "event")]
    pub(crate) kind: Option<String>,
    /// Only this sample of each kind.
    #[arg(long, conflicts_with = "event")]
    pub(crate) sample: Option<String>,
    /// Only this report, showing a sample view.
    #[arg(long, conflicts_with = "event")]
    pub(crate) report: Option<String>,
    /// A forge's event file, as its webhook delivers it, `-` for
    /// standard input, read by each source of the config as its
    /// webhook reads it, in place of a sample event.
    #[arg(long)]
    pub(crate) event: Option<String>,
    /// The forge whose event the file is.
    #[arg(long, value_enum, default_value_t = RunForge::Github)]
    pub(crate) from: RunForge,
    /// The app whose event the file is, as herald's event JSON: checked
    /// against its kind, the app's projects and its routes as the HTTP API
    /// checks it, and rendered on each of the app's routes that takes it,
    /// in place of a forge's event.
    #[arg(long, requires = "event", conflicts_with_all = ["from", "event_name"])]
    pub(crate) app: Option<String>,
    /// The event's name, as the forge's event header names it
    /// (`pull_request`, `Merge Request Hook`); its release event where
    /// absent.
    #[arg(long, requires = "event")]
    pub(crate) event_name: Option<String>,
    /// Say this output is private, so an event of a private or internal
    /// repository is shown; without it, or `[cli] private`, each route
    /// it reaches says "(private)" alone (ADR-0080).
    #[arg(long, requires = "event")]
    pub(crate) private: bool,
    /// Render each route that groups against the file's event, or
    /// every sample of each kind it takes, as one group under this key.
    #[arg(long)]
    pub(crate) group: Option<String>,
    /// What is printed of each route's message.
    #[arg(long, value_enum, default_value_t = PreviewFormat::Text)]
    pub(crate) format: PreviewFormat,
    /// Read no config: render each kind's samples, with the template
    /// herald ships for it, on a destination of this kind reached the way
    /// it is first set up.
    #[arg(long, conflicts_with_all = ["event", "route"])]
    pub(crate) destination: Option<String>,
}

/// The config `herald preview --destination` renders against: a
/// destination of the kind `kind` names, read on a host whose environment
/// is `vars` as if at `path`, or why `kind` names none, naming the kinds
/// it may (ADR-0095 decision 3).
pub(super) fn destined(
    kind: &str,
    path: &str,
    vars: &BTreeMap<String, String>,
) -> Result<Config, Lines> {
    let kinds = herald_compose::kinds();
    let text = herald_config::destined(kind, &kinds).ok_or_else(|| {
        format!(
            "--destination names no destination kind that renders a template; the kinds are {}",
            kinds.previewed().join(", ")
        )
    })?;
    super::loaded(path, &text, vars)
}

/// What `herald preview` was asked for, as given.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Asked<'a> {
    /// Only the route of this id.
    pub(crate) route: Option<&'a str>,
    /// Only this kind's samples.
    pub(crate) kind: Option<&'a str>,
    /// Only the sample of this name.
    pub(crate) sample: Option<&'a str>,
    /// Only the report of this name.
    pub(crate) report: Option<&'a str>,
    /// Each route that groups, rendering one group under this key.
    pub(crate) group: Option<&'a str>,
}

/// What `asked` names, each a route, kind, sample or report of `config`.
struct Named {
    route: Option<RouteId>,
    kind: Option<Kind>,
    sample: Option<Sample>,
}

/// Each route's templates rendered as `flags` say, standard input read
/// from `input` where `--event -` names it, after a line on standard error
/// for each value the config reads from the host's environment (ADR-0095,
/// ADR-0006).
pub(super) async fn previewing(
    config: &Config,
    flags: &Flags,
    (input, connect): (&mut dyn Read, Connect<'_>),
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    let asked = Asked {
        route: flags.route.as_deref(),
        kind: flags.kind.as_deref(),
        sample: flags.sample.as_deref(),
        report: flags.report.as_deref(),
        group: flags.group.as_deref(),
    };
    let file = flags.event.as_deref().map(|path| EventFile {
        forge: flags.from.forge(),
        app: flags.app.as_deref(),
        path,
        name: flags.event_name.as_deref(),
        printed: herald_core::Printed::of(flags.private, config.cli.private),
    });
    for read in config.read_from_env() {
        say(err, &read);
    }
    shown_as(
        config,
        (asked, flags.format),
        (file, input, connect),
        (out, err),
    )
    .await
}

/// Each route's templates rendered as `asked` says, against the events the
/// config's sources map a forge's event file to, standard input read from
/// `input` where it names it, or the samples of each kind it takes, as its
/// destination would show them; or, under `group`, each grouping route's
/// as one group: printed in `format`, each route an event the output
/// withholds reaches saying "(private)" alone; the value of each header of
/// the requests it shows handed through `connect` to what the output
/// leaves where it stands alone.
async fn shown_as(
    config: &Config,
    (asked, format): (Asked<'_>, PreviewFormat),
    (event_file, input, connect): (Option<EventFile<'_>>, &mut dyn Read, Connect<'_>),
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    let named = match named(config, asked) {
        Ok(named) => named,
        Err(message) => {
            say(err, &message);
            return MISTAKEN;
        }
    };
    let only = named.route.as_ref();
    let (shown, withheld) = match event_file {
        Some(file) => match event::events(config, file, input) {
            Ok(read) => (
                read.taken(match asked.group {
                    Some(key) => preview_delivered_group(config, (key, &read.events), only),
                    None => preview_delivered(config, &read.events, only),
                }),
                event::withheld(&read.events, file.printed),
            ),
            Err(message) => {
                said(err, &message);
                return MISTAKEN;
            }
        },
        None => (
            preview_samples(
                config,
                Sampling {
                    only,
                    kind: named.kind.as_ref(),
                    sample: named.sample,
                    report: asked.report,
                    group: asked.group,
                },
            ),
            false,
        ),
    };
    if shown.is_empty() {
        say(err, &unpreviewed(asked, event_file.is_some()));
        return MISTAKEN;
    }
    let code = if shown
        .iter()
        .all(|shown| shown.envelopes || shown.rendered.is_ok())
    {
        DONE
    } else {
        STOPPED
    };
    if withheld {
        private(&shown, format, out);
        return code;
    }
    match format {
        PreviewFormat::Text => {
            for shown in &shown {
                rendered(shown, out);
            }
        }
        PreviewFormat::Wire => {
            for shown in &shown {
                let (lines, headers) = preview::wire_lines(config, shown).await;
                for header in &headers {
                    connect.hand(header);
                }
                said(out, &lines.into_iter().collect());
            }
        }
        PreviewFormat::Json => {
            let mut all = Vec::new();
            for shown in &shown {
                let (json, headers) = preview::as_json(config, shown).await;
                for header in &headers {
                    connect.hand(header);
                }
                all.push(json);
            }
            say_json(out, &Value::Array(all).to_string());
        }
    }
    code
}

/// The route, kind and sample `asked` names, or why one names none of
/// `config`'s, which says only the names it has.
fn named(config: &Config, asked: Asked<'_>) -> Result<Named, String> {
    let routes: Vec<(&str, RouteId)> = config
        .routes
        .iter()
        .map(|route| (route.route.id.as_str(), route.route.id.clone()))
        .collect();
    let kinds: Vec<(&str, Kind)> = config
        .kinds
        .iter()
        .map(|spec| (spec.kind.as_str(), spec.kind.clone()))
        .collect();
    let reports: Vec<(&str, ())> = config
        .reports
        .keys()
        .map(|name| (name.as_str(), ()))
        .collect();
    picked(asked.report, ("--report", "report"), &reports)?;
    Ok(Named {
        route: picked(asked.route, ("--route", "route"), &routes)?,
        kind: picked(asked.kind, ("--kind", "kind"), &kinds)?,
        sample: picked(
            asked.sample,
            ("--sample", "sample"),
            &Sample::ALL.map(|sample| (sample.name(), sample)),
        )?,
    })
}

/// What of `known` the name `given` names, or why `flag` names no `what`:
/// it names none of `known`, which it names, or the config's none.
fn picked<T: Clone>(
    given: Option<&str>,
    (flag, what): (&str, &str),
    known: &[(&str, T)],
) -> Result<Option<T>, String> {
    let Some(given) = given else {
        return Ok(None);
    };
    if let Some((_, found)) = known.iter().find(|(name, _)| *name == given) {
        return Ok(Some(found.clone()));
    }
    let names: Vec<&str> = known.iter().map(|(name, _)| *name).collect();
    Err(if names.is_empty() {
        format!("{flag} names no {what}, and the config has none")
    } else {
        format!(
            "{flag} names no {what}; the {what}s are {}",
            names.join(", ")
        )
    })
}

/// Why nothing was previewed as `asked`, whose every name is known, of an
/// event file where `evented`: no route it names takes what it asks for.
fn unpreviewed(asked: Asked<'_>, evented: bool) -> String {
    let route = asked
        .route
        .map(|id| format!(" \"{id}\""))
        .unwrap_or_default();
    let grouping = if asked.group.is_some() {
        " that groups"
    } else {
        ""
    };
    let what = match (asked.report, asked.kind) {
        (Some(report), _) => format!("the report \"{report}\""),
        (None, Some(kind)) => format!("\"{kind}\" events"),
        (None, None) if evented => "the event".to_owned(),
        (None, None) => "events".to_owned(),
    };
    let sample = asked
        .sample
        .map(|sample| format!(" with a {sample} sample"))
        .unwrap_or_default();
    format!("nothing to preview: no route{route}{grouping} takes {what}{sample}")
}

/// Each of `shown` printed in `format` as a route an event the output
/// withholds reaches: its head and "(private)" alone.
fn private(shown: &[Previewed], format: PreviewFormat, out: &mut dyn Write) {
    match format {
        PreviewFormat::Text | PreviewFormat::Wire => {
            for shown in shown {
                say(
                    out,
                    &format!("{}: {}", preview::head(shown), Event::PRIVATELY_NAMED),
                );
            }
        }
        PreviewFormat::Json => {
            let all: Vec<Value> = shown
                .iter()
                .map(|shown| {
                    json!({
                        "route": shown.route.as_str(),
                        "destination": shown.destination.as_str(),
                        "against": Value::Null,
                        "private": true,
                    })
                })
                .collect();
            say_json(out, &Value::Array(all).to_string());
        }
    }
}

/// `shown` printed as its destination would show it, or with why its
/// templates cannot render the event; a route that publishes envelopes
/// says so.
pub(crate) fn rendered(shown: &Previewed, out: &mut dyn Write) {
    said(out, &preview::rendered(shown).into_iter().collect());
}
