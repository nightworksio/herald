//! `herald doctor`: what a config asks for that a layer cannot serve, read
//! offline or, with `--online`, against every secret and each destination
//! (ADR-0002), printed as lines or as JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use clap::{Args, ValueEnum};
use herald_compose::{Composed, Host, Hosting, ServingOn, Through, told};
use herald_config::{Config, Rotation, Uses};
use herald_crypto::RingSigner;
use herald_environment::{EnvSecrets, SystemClock};
use herald_flows::{
    Announced, EGRESS_GUARDED, Federation, Findings, Gap, Here, Outcome, Tier, Workflow, Wrangler,
    approve_bot_doctored, approve_tokens_doctored, cut_short, doctor, egress_guarded, handed_over,
    kept_tokens, keys, online, recalls, shared, trial,
};
use herald_kinds::{GITHUB_API_URL, GITHUB_WORKFLOW_REF};
use herald_ports::{Clock as _, Keyring, Secrets as _, Store};
use schemars::JsonSchema;
use serde::Serialize;

use super::cli::{Layer, Running};
use super::output::{say, say_json};
use super::serving::hosting;
use super::stores::{Native, composed};
use super::{Connect, DONE, MISTAKEN, STOPPED, place};

mod federation;
mod wrangler;

/// How doctor prints its findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Format {
    /// One line per finding.
    Text,
    /// One JSON document, as `herald-doctor.schema.json` describes it.
    Json,
}

/// How a doctor run is asked for.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Args)]
pub(crate) struct DoctorArgs {
    /// The layer to check the config for.
    #[arg(long, value_enum, default_value_t = Layer(Hosting::Actions))]
    pub(crate) layer: Layer,
    /// How to print what it finds.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    pub(crate) format: Format,
    /// Also read every secret, and ask each destination whether it takes
    /// its credential and grants what each route needs, posting nothing.
    #[arg(long)]
    pub(crate) online: bool,
    /// Also post one test message to each route's destination, kept apart
    /// from every record a real announcement reads.
    #[arg(long, requires = "online")]
    pub(crate) post: bool,
    /// Print instead each permission each destination and source of the
    /// config needs at its platform, the routes, views, rules and merge
    /// queues that need it, and each host it calls, as lines (ADR-0100).
    #[arg(long, conflicts_with_all = ["online", "post"])]
    pub(crate) permissions: bool,
    /// Also fail on each value still to fill: a whole string written
    /// "<…>" in place of a value (ADR-0006).
    #[arg(long)]
    pub(crate) strict: bool,
}

/// `herald doctor` as asked, with the Worker's own `wrangler.toml` where
/// `--wrangler` names it (ADR-0116).
#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Doctoring {
    #[command(flatten)]
    pub(crate) asked: DoctorArgs,
    /// On the worker layer, the Worker's own wrangler.toml, read for its
    /// cron triggers and bindings; wrangler.toml beside the config where
    /// unset.
    #[arg(long, value_name = "PATH")]
    pub(crate) wrangler: Option<String>,
}

/// The test messages `herald doctor --post` posts, kept in a store of their
/// own.
pub(crate) struct Posting;

impl<H: Host> Through<H> for Posting {
    type Done = Vec<Announced>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Vec<Announced> {
        trial(serving.config, serving.connected, serving.ports, run).await
    }
}

/// Whether the store keeps the installation tokens of each GitHub App that
/// keeps them, minting one for each.
struct Keeping;

impl<H: Host> Through<H> for Keeping {
    type Done = Findings;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Findings {
        let ports = serving.ports;
        kept_tokens(
            serving.connected,
            (ports.signer, ports.store.tokens(), ports.clock.now()),
            serving.config.store.kind(),
        )
        .await
    }
}

/// Whether each peer whose rotation is signed handed over to keys
/// herald.toml does not pin, which instances' tombstones fill a herald
/// source's share, and which sources' last polls stopped at the most pages
/// one poll reads, as the store keeps them (ADR-0049, ADR-0128).
struct Rotating;

impl<H: Host> Through<H> for Rotating {
    type Done = Findings;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Findings {
        let mut findings = handed_over(serving.config, &serving.ports.store.published()).await;
        findings.extend(shared(serving.config, &serving.ports.store.cursors()).await);
        findings.extend(cut_short(serving.config, &serving.ports.store.cursors()).await);
        findings.extend(approve_tokens_doctored(serving).await);
        findings.extend(approve_bot_doctored(serving).await);
        findings.extend(
            recalls(
                serving.config,
                (
                    &serving.ports.store.cursors(),
                    &serving.ports.store.recalls(),
                    &serving.ports.store.ledger(),
                ),
            )
            .await,
        );
        findings
    }
}

/// What each route's test message did, as findings: a note where it was
/// posted, and a gap where it was not.
pub(crate) fn posted(config: &Config, tried: &[Announced]) -> Findings {
    let mut findings = Findings::default();
    for announced in tried {
        let id = announced.route.as_str();
        let index = config
            .routes
            .iter()
            .position(|route| route.route.id == announced.route)
            .unwrap_or_default();
        if let Outcome::Sent { steps } = &announced.outcome {
            findings.notes.push(format!(
                "A test message was posted on the route {id} ({}).",
                told::steps(steps)
            ));
        } else {
            findings.gaps.push(Gap {
                feature: format!("posting a test message on the route {id}"),
                key: format!("routes[{index}]"),
                why: told::report(announced).text,
                first_layer: None,
            });
        }
    }
    findings
}

/// The first layer that serves a gap, as the JSON names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FirstLayer {
    /// The CLI in a workflow or any CI.
    Actions,
    /// A serverless driver's endpoint.
    Serverless,
    /// A process of its own that holds its endpoint open.
    Container,
}

impl From<Tier> for FirstLayer {
    fn from(tier: Tier) -> Self {
        match tier {
            Tier::Actions => Self::Actions,
            Tier::Serverless => Self::Serverless,
            Tier::Container => Self::Container,
        }
    }
}

/// A feature the config asks for that the layer cannot serve.
#[derive(Debug, Serialize, JsonSchema)]
struct Gapped<'a> {
    /// What the config asks for.
    feature: &'a str,
    /// The config key that asks for it.
    key: &'a str,
    /// Why it cannot be served, and what would serve it.
    why: &'a str,
    /// The first layer that serves it; null where none does until the
    /// config or the platform changes.
    #[schemars(required)]
    first_layer: Option<FirstLayer>,
}

/// What `herald doctor --format json` prints.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(title = "herald doctor")]
struct Report<'a> {
    /// The layer the config is checked for, as `--layer` names it.
    layer: &'a str,
    /// Whether every secret was read and each destination asked.
    online: bool,
    /// The features that cannot be served.
    gaps: Vec<Gapped<'a>>,
    /// What holds, at a cost worth knowing.
    notes: &'a [String],
    /// What no run could get past.
    mistakes: &'a [String],
    /// Each value still to fill, as a placeholder holds its place, with
    /// what no run reads until it is filled.
    unfilled: &'a [String],
    /// The instance among other heralds; null where the config takes no
    /// part among them.
    #[schemars(required)]
    federation: Option<federation::FederationJson<'a>>,
}

/// `gap` as the JSON names it.
fn gapped_json(gap: &Gap) -> Gapped<'_> {
    Gapped {
        feature: &gap.feature,
        key: &gap.key,
        why: &gap.why,
        first_layer: gap.first_layer.map(FirstLayer::from),
    }
}

/// The JSON Schema of what `herald doctor --format json` prints, as
/// committed in `herald-doctor.schema.json`.
#[must_use]
pub fn schema() -> String {
    let schema = schemars::schema_for!(Report<'static>);
    format!(
        "{}\n",
        serde_json::to_string_pretty(&schema).unwrap_or_default()
    )
}

/// The settings doctor finds where it runs: the egress guard and every
/// layer's round secrets, read through `secrets`.
pub(crate) async fn here(
    vars: &BTreeMap<String, String>,
    secrets: &EnvSecrets,
    online: bool,
) -> Here {
    let named: BTreeSet<&str> = Hosting::ALL
        .into_iter()
        .flat_map(Hosting::round_secrets)
        .copied()
        .collect();
    let mut round_secrets = BTreeSet::new();
    for name in named {
        if secrets.secret(name).await.is_ok() {
            round_secrets.insert(name.to_owned());
        }
    }
    Here {
        online,
        guarded: egress_guarded(vars.get(EGRESS_GUARDED).map(String::as_str)),
        round_secrets,
        models: herald_compose::ASKS_MODELS,
        wrangler: None,
    }
}

/// The workflow file this run is from, where GitHub Actions names it in
/// `vars`.
fn running(vars: &BTreeMap<String, String>) -> Option<Workflow> {
    let named = vars.get(GITHUB_WORKFLOW_REF)?;
    let api = vars.get(GITHUB_API_URL)?;
    Workflow::running(api, named)
}

/// The layer the command `run` runs on, where it warns of the gaps it
/// leaves (ADR-0002).
pub(crate) fn warning(run: &Running, vars: &BTreeMap<String, String>) -> Option<Hosting> {
    match run {
        Running::Server { .. } => Some(hosting(vars)),
        Running::Lambda => Some(Hosting::Lambda),
        Running::Followers(_) | Running::ApproveToken(_) | Running::Withdraw { .. } => None,
        Running::Announce { .. } | Running::Poll { .. } | Running::Merge | Running::Housekeep => {
            Some(Hosting::Actions)
        }
    }
}

/// The gaps `config` leaves on `layer`, as every command warns of them.
pub(crate) async fn gaps(
    config: &Config,
    hosting: Hosting,
    vars: &BTreeMap<String, String>,
) -> Vec<Gap> {
    let secrets = EnvSecrets::from_vars(vars.clone());
    let here = here(vars, &secrets, false).await;
    doctor(config, &hosting.layer(), &Hosting::layers(), &here).gaps
}

/// What doctor finds in `config`, as the host `asked` names reads it, for
/// `asked`, on a Worker as `wrangler` declares it where doctor read it.
async fn findings(
    config: &Config,
    (asked, wrangler): (DoctorArgs, Option<Wrangler>),
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> Findings {
    let config = &config.clone().on(asked.layer.0.name());
    let secrets = EnvSecrets::from_vars(vars.clone());
    let here = Here {
        wrangler,
        ..here(vars, &secrets, asked.online).await
    };
    let mut findings = doctor(config, &asked.layer.0.layer(), &Hosting::layers(), &here);
    findings.notes.insert(0, deadlined(config));
    findings.extend(herald_flows::secrets(config, &secrets, &here).await);
    findings.extend(keys(config, &secrets, &RingSigner::default()).await);
    findings.extend(herald_flows::granted(config, SystemClock.now()));
    if asked.online {
        let dry = |uses| {
            Composed::dry(
                Native::new(vars, connect),
                config.clone(),
                uses,
                place(vars),
            )
        };
        let composed = match dry(Uses::Polls).await {
            Err(unpolled) => dry(Uses::Announces).await.inspect(|_| {
                findings
                    .notes
                    .push(format!("No source is asked, as {unpolled}."));
            }),
            polled => polled,
        };
        match composed {
            Ok(composed) => {
                findings.extend(
                    online(
                        composed.connected(),
                        (&RingSigner::default(), SystemClock.now()),
                        composed.streams(),
                        running(vars).as_ref(),
                    )
                    .await,
                );
                findings.extend(
                    herald_flows::codeowners(config, composed.connected(), SystemClock.now()).await,
                );
                findings.extend(herald_flows::forge_teams(config, composed.connected()).await);
                if asked.post {
                    let tried = composed.run(Posting).await;
                    findings.extend(posted(config, &tried));
                }
            }
            Err(why) => findings
                .notes
                .push(format!("No destination is asked, as {why}.")),
        }
        if config.github_apps.values().any(|app| app.store_token) {
            findings.extend(keeping(config, asked.layer.0, vars, connect).await);
        }
        if config
            .peers
            .values()
            .any(|peer| peer.rotation == Rotation::Signed)
        {
            findings.extend(rotating(config, asked.layer.0, vars, connect).await);
        }
    }
    findings
}

/// Whether the store `config` keeps records in on `hosting` keeps the
/// installation tokens of each GitHub App that keeps them.
async fn keeping(
    config: &Config,
    hosting: Hosting,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> Findings {
    match composed(config, vars, connect, hosting, Uses::Polls, place(vars)).await {
        Ok(composed) => composed.run(Keeping).await,
        Err(why) => Findings {
            notes: vec![format!("No installation token is kept, as {why}.")],
            ..Findings::default()
        },
    }
}

/// Whether each peer whose rotation is signed handed over to keys
/// herald.toml does not pin, in the store `config` keeps records in on
/// `hosting`.
async fn rotating(
    config: &Config,
    hosting: Hosting,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> Findings {
    match composed(config, vars, connect, hosting, Uses::Polls, place(vars)).await {
        Ok(composed) => composed.run(Rotating).await,
        Err(why) => Findings {
            notes: vec![format!("No peer's key set is read, as {why}.")],
            ..Findings::default()
        },
    }
}

/// The exit code `findings` call for, each value still to fill a stop
/// where `strict` (ADR-0002).
pub(crate) fn code(findings: &Findings, strict: bool) -> u8 {
    if !findings.mistakes.is_empty() {
        MISTAKEN
    } else if findings.gaps.is_empty() && (!strict || findings.unfilled.is_empty()) {
        DONE
    } else {
        STOPPED
    }
}

/// `gap` as one line.
pub(crate) fn gapped(gap: &Gap) -> String {
    let first = gap.first_layer.map_or_else(String::new, |tier| {
        format!(" The {} layer is the first that serves it.", tier.name())
    });
    format!(
        "{}: {} cannot be served: {}.{first}",
        gap.key, gap.feature, gap.why
    )
}

/// `findings` for `asked`, printed as `asked` says to `out`.
fn printed(
    path: &str,
    asked: DoctorArgs,
    (findings, shown): (&Findings, Option<&Federation>),
    out: &mut dyn Write,
) -> u8 {
    match asked.format {
        Format::Json => {
            let report = Report {
                layer: asked.layer.0.name(),
                online: asked.online,
                gaps: findings.gaps.iter().map(gapped_json).collect(),
                notes: &findings.notes,
                mistakes: &findings.mistakes,
                unfilled: &findings.unfilled,
                federation: shown.map(federation::FederationJson::from),
            };
            say_json(out, &serde_json::to_string(&report).unwrap_or_default());
        }
        Format::Text => {
            say(
                out,
                &format!("{path} reads, its names resolve and its templates render."),
            );
            for line in findings
                .notes
                .iter()
                .cloned()
                .chain(findings.gaps.iter().map(gapped))
                .chain(findings.unfilled.iter().cloned())
                .chain(findings.mistakes.iter().cloned())
                .chain(shown.into_iter().flat_map(federation::lines))
            {
                say(out, &line);
            }
        }
    }
    code(findings, asked.strict)
}

/// How long a poll takes work, as `[run] deadline` says (ADR-0133).
fn deadlined(config: &Config) -> String {
    format!(
        "A poll takes sources, events and sends for {:#} after it starts, as [run] deadline says, and the next poll takes the rest; keep it below the job's or the host's own timeout.",
        config.run.deadline
    )
}

/// `herald doctor` on `config`, read from `path`, as `doctoring` asks.
pub(crate) async fn doctoring(
    config: &Config,
    path: &str,
    doctoring: &Doctoring,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    let asked = doctoring.asked;
    let (wrangler, unread) = match deployed(path, doctoring, asked.layer.0) {
        Ok(read) => read,
        Err(why) => {
            say(err, &why);
            return MISTAKEN;
        }
    };
    let mut findings = Box::pin(findings(config, (asked, wrangler), vars, connect)).await;
    findings.notes.extend(unread);
    if config.names_files {
        findings.notes.extend(crate::reach(path, vars));
    }
    let secrets = EnvSecrets::from_vars(vars.clone());
    let mut shown = herald_flows::federation(
        config,
        &asked.layer.0.layer(),
        (&secrets, &RingSigner::default()),
        &findings.gaps,
    )
    .await;
    if asked.online
        && let Some(shown) = &mut shown
    {
        federation::reached(config, connect, shown).await;
    }
    printed(path, asked, (&findings, shown.as_ref()), out)
}

/// The Worker's own `wrangler.toml` on the worker layer, where `doctoring`
/// names it or one stands beside the config at `path`, or else a note that
/// doctor reads the shipped one.
///
/// # Errors
///
/// Why the file `--wrangler` names cannot be read, or why it is named on
/// another layer.
fn deployed(
    path: &str,
    doctoring: &Doctoring,
    layer: Hosting,
) -> Result<(Option<Wrangler>, Option<String>), String> {
    let named = doctoring.wrangler.as_deref();
    if layer != Hosting::Worker {
        return match named {
            Some(_) => Err(format!(
                "--wrangler is read on the worker layer alone, not the {} layer",
                layer.name()
            )),
            None => Ok((None, None)),
        };
    }
    let at = wrangler::path(path, named);
    match std::fs::read_to_string(&at) {
        Ok(text) => wrangler::read(&at, &text).map(|read| (Some(read), None)),
        Err(error) if named.is_none() && error.kind() == std::io::ErrorKind::NotFound => Ok((
            None,
            Some(format!(
                "No {} stands beside the config, so doctor reads the Worker's rounds as deploy/worker/wrangler.toml ships them; give --wrangler <path> to read the Worker's own.",
                wrangler::BESIDE
            )),
        )),
        Err(error) => Err(format!("{at} could not be read: {error}")),
    }
}

/// `herald doctor` on a config that could not be read, as `message` says,
/// with what `[files] allowed` may reach as its note where `reach` says it,
/// printed as JSON where `asked` says so; `None` where it prints lines.
pub(crate) fn unread(
    asked: DoctorArgs,
    message: &str,
    reach: Option<String>,
    out: &mut dyn Write,
) -> Option<u8> {
    (asked.format == Format::Json).then(|| {
        let mistakes: Vec<String> = message.lines().map(ToOwned::to_owned).collect();
        let findings = Findings {
            mistakes,
            notes: reach.into_iter().collect(),
            ..Findings::default()
        };
        printed("", asked, (&findings, None), out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_first_layer_is_named_in_json_as_its_tier_is() {
        for tier in [Tier::Actions, Tier::Serverless, Tier::Container] {
            assert_eq!(
                serde_json::to_value(FirstLayer::from(tier)).unwrap(),
                tier.name()
            );
        }
    }
}
