//! `herald doctor`: what a config asks for that a layer cannot serve, read
//! offline or, with `--online`, against every secret, each destination and
//! the Actions settings of the repository holding the config (ADR-0002,
//! ADR-0117), printed as lines or as JSON. Online, it also reads the
//! secrets the Secrets Manager secret `HERALD_SECRETS_ARN` names holds, as
//! `herald lambda` does (ADR-0135).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use clap::{Args, ValueEnum};
use herald_compose::{Composed, Host, Hosting, ServingOn, Through, told};
use herald_config::{Config, Rotation, Uses};
use herald_core::{Facts, Lines, web_url};
use herald_crypto::{RingSigner, SystemRandom};
use herald_environment::{EnvSecrets, SystemClock};
use herald_flows::{
    EGRESS_GUARDED, Federation, Findings, Gap, Here, Outcome, Tier, Tried, Workflow, Wrangler,
    approve_bot_doctored, approve_tokens_doctored, cut_short, doctor, egress_guarded, handed_over,
    kept_tokens, keys, online, opened_sessions, recalls, shared, trial,
};
use herald_native::{NativeSockets, TokioTimer};
use herald_ports::{Keyring, Store};
use lunarlight_ci::{Ci, Job};
use lunarlight_clock::Clock as _;
use lunarlight_secret::Secrets as _;
use schemars::JsonSchema;
use serde::Serialize;

use super::cli::{Layer, Running};
use super::lambda::{SECRETS_ARN, managed};
use super::output::{say, say_json};
use super::serving::hosting;
use super::stores::Native;
use super::{Connect, DONE, MISTAKEN, STOPPED, place, worded};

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
    /// Also read every secret, ask each destination whether it takes its
    /// credential and grants what each route needs, and open each session a
    /// destination holds until its platform takes it up, posting nothing.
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
    /// With `--permissions`, print instead the `permissions:` a job of this
    /// CI grants its own token for the config (ADR-0100).
    #[arg(long = "for", value_enum, requires = "permissions")]
    pub(crate) job: Option<TokenOf>,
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

/// The CI whose job's own token `--for` prints the `permissions:` for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TokenOf {
    /// GitHub Actions, whose job's own token is `GITHUB_TOKEN`.
    Actions,
}

/// The test messages `herald doctor --post` posts, kept in a store of their
/// own.
pub(crate) struct Posting;

impl<H: Host> Through<H> for Posting {
    type Done = Vec<Tried>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        run: &str,
    ) -> Vec<Tried> {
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
/// posted, naming the post's link or its id as its destination answered
/// them, and a gap where it was not.
pub(crate) fn posted(config: &Config, tried: &[Tried]) -> Findings {
    let mut findings = Findings::default();
    for Tried { announced, posted } in tried {
        let id = announced.route.as_str();
        let index = config
            .routes
            .iter()
            .position(|route| route.route.id == announced.route)
            .unwrap_or_default();
        if let Outcome::Sent { steps } = &announced.outcome {
            findings.notes.push(format!(
                "A test message was posted on the route {id} ({}){}.",
                told::steps(steps),
                at(posted.as_ref())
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

/// Where a test message landed, as its destination answered: its link, or
/// its id where it gave no link.
fn at(posted: Option<&Facts>) -> String {
    let link = posted
        .and_then(|facts| facts.permalink.as_deref())
        .filter(|link| web_url(link));
    match (link, posted.and_then(|facts| facts.message.as_deref())) {
        (Some(link), _) => format!(": {link}"),
        (None, Some(message)) => {
            format!(" as message {message}, its destination answering no link")
        }
        (None, None) => ", its destination answering no link or id".to_owned(),
    }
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
        if secrets.get(name).await.is_ok() {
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
    let job = Job::of(Ci::GithubActions, &vars.iter().collect());
    Some(Workflow::running(job.api_url()?, job.workflow()?))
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
    unstood(
        config,
        doctor(config, &hosting.layer(), &Hosting::layers(), &here),
    )
    .gaps
}

/// `findings` with each value a placeholder of `config` stands in as named
/// by its keys, still to fill, so doctor never tells a stand-in as the
/// value it holds the place of (ADR-0006).
fn unstood(config: &Config, findings: Findings) -> Findings {
    let line = |line: String| config.unstood(&line);
    Findings {
        gaps: findings
            .gaps
            .into_iter()
            .map(|gap| Gap {
                feature: line(gap.feature),
                why: line(gap.why),
                ..gap
            })
            .collect(),
        notes: findings.notes.into_iter().map(line).collect(),
        mistakes: findings.mistakes.into_iter().map(line).collect(),
        unfilled: findings.unfilled,
    }
}

/// The secrets the Secrets Manager secret [`SECRETS_ARN`] names holds,
/// read with the AWS credentials in `vars` where `online` asks, as
/// `herald lambda` reads them (ADR-0135): none offline or where it names
/// none, and the gap saying why where it cannot be read.
async fn stored(
    online: bool,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> (BTreeMap<String, String>, Option<Gap>) {
    let Some(arn) = vars
        .get(SECRETS_ARN)
        .filter(|arn| online && !arn.is_empty())
    else {
        return (BTreeMap::new(), None);
    };
    match managed(arn, vars, connect).await {
        Ok(held) => (held, None),
        Err(why) => (
            BTreeMap::new(),
            Some(Gap {
                feature: "reading the secrets Secrets Manager holds".to_owned(),
                key: SECRETS_ARN.to_owned(),
                why,
                first_layer: None,
            }),
        ),
    }
}

/// What doctor finds in `config`, as the host `asked` names reads it, for
/// `asked`, on a Worker as `wrangler` declares it where doctor read it, with
/// the secrets `vars` names and those a secret store `held`.
async fn findings(
    config: &Config,
    (asked, wrangler): (DoctorArgs, Option<Wrangler>),
    (vars, held): (&BTreeMap<String, String>, &BTreeMap<String, String>),
    connect: Connect<'_>,
) -> Findings {
    let config = &config.clone().on(asked.layer.0.name());
    let secrets = EnvSecrets::from_vars(vars.clone()).holding(held.clone());
    let here = Here {
        wrangler,
        ..here(vars, &secrets, asked.online).await
    };
    let mut findings = doctor(config, &asked.layer.0.layer(), &Hosting::layers(), &here);
    findings.notes.insert(0, deadlined(config));
    findings.extend(herald_flows::secrets(config, &secrets, &here).await);
    findings.extend(keys(config, &secrets, &RingSigner::new(SystemRandom)).await);
    findings.extend(herald_flows::granted(config, SystemClock.now()));
    if asked.online {
        let dry = |uses| {
            Composed::dry(
                Native::new(vars, connect).holding(held.clone()),
                config.clone(),
                uses,
                place(vars),
            )
        };
        let composed = match dry(Uses::Polls).await {
            Err(unpolled) => dry(Uses::Announces).await.inspect(|_| {
                findings
                    .notes
                    .extend(because("No source is asked", &unpolled));
            }),
            polled => polled,
        };
        match composed {
            Ok(composed) => {
                findings.extend(
                    online(
                        composed.connected(),
                        (&RingSigner::new(SystemRandom), SystemClock.now()),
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
                .extend(because("No destination is asked", &why)),
        }
        if config
            .destinations
            .values()
            .any(|destination| destination.carried().is_some_and(|carried| !carried.posted))
        {
            findings.extend(sessions(config, (vars, held), connect).await);
        }
        if config.github_apps.values().any(|app| app.store_token) {
            findings.extend(keeping(config, asked.layer.0, (vars, held), connect).await);
        }
        if config
            .peers
            .values()
            .any(|peer| peer.rotation == Rotation::Signed)
        {
            findings.extend(rotating(config, asked.layer.0, (vars, held), connect).await);
        }
    }
    findings
}

/// A note for each part of `why`: that `undone`, as that part says.
pub(crate) fn because(undone: &str, why: &Lines) -> Vec<String> {
    why.parts()
        .iter()
        .map(|part| format!("{undone}, as {part}."))
        .collect()
}

/// Whether each session a destination of `config` holds is taken up,
/// opened once through the sockets `herald server` opens, each waited on
/// for at most `[server] silence`, with the secrets `vars` names and those
/// a secret store `held`.
async fn sessions(
    config: &Config,
    (vars, held): (&BTreeMap<String, String>, &BTreeMap<String, String>),
    connect: Connect<'_>,
) -> Findings {
    async {
        let silence = std::time::Duration::try_from(config.server.silence).unwrap_or_default();
        let sockets = worded(NativeSockets::under(config.session_domains(), silence))?;
        let native = Native::new(vars, connect).holding(held.clone());
        let composed = Composed::dry(native, config.clone(), Uses::Serves, place(vars)).await?;
        Ok::<_, Lines>(
            opened_sessions(composed.connected(), &sockets, (&TokioTimer, silence)).await,
        )
    }
    .await
    .unwrap_or_else(|why| Findings {
        notes: because("No session is opened", &why),
        ..Findings::default()
    })
}

/// herald composed on the native binary as `hosting` describes it, as a
/// poll uses the config, with the secrets `vars` names and those a secret
/// store `held`.
async fn polling<'a>(
    config: &Config,
    (vars, held): (&'a BTreeMap<String, String>, &BTreeMap<String, String>),
    connect: Connect<'a>,
    hosting: Hosting,
) -> Result<Composed<'a, Native<'a>>, Lines> {
    let native = Native::new(vars, connect).holding(held.clone());
    Composed::new(native, config.clone(), hosting, Uses::Polls, place(vars)).await
}

/// Whether the store `config` keeps records in on `hosting` keeps the
/// installation tokens of each GitHub App that keeps them.
async fn keeping(
    config: &Config,
    hosting: Hosting,
    (vars, held): (&BTreeMap<String, String>, &BTreeMap<String, String>),
    connect: Connect<'_>,
) -> Findings {
    match polling(config, (vars, held), connect, hosting).await {
        Ok(composed) => composed.run(Keeping).await,
        Err(why) => Findings {
            notes: because("No installation token is kept", &why),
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
    (vars, held): (&BTreeMap<String, String>, &BTreeMap<String, String>),
    connect: Connect<'_>,
) -> Findings {
    match polling(config, (vars, held), connect, hosting).await {
        Ok(composed) => composed.run(Rotating).await,
        Err(why) => Findings {
            notes: because("No peer's key set is read", &why),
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
    let (held, unstored) = stored(asked.online, vars, connect).await;
    let mut findings = Box::pin(findings(config, (asked, wrangler), (vars, &held), connect)).await;
    findings.notes.extend(unread);
    findings.gaps.extend(unstored);
    if asked.online {
        findings.extend(crate::actions_policy::doctored(config, path, vars, connect).await);
    }
    if config.names_files {
        findings.notes.extend(crate::reach(path, vars));
    }
    if let Some(needs) = crate::text(path)
        .ok()
        .and_then(|text| crate::needs(path, &text, vars).ok())
    {
        let granted = herald_config::granted(config, &needs);
        findings.notes.extend(crate::permissions::beyond(&granted));
    }
    let secrets = EnvSecrets::from_vars(vars.clone()).holding(held);
    let mut shown = herald_flows::federation(
        config,
        &asked.layer.0.layer(),
        (&secrets, &RingSigner::new(SystemRandom)),
        &findings.gaps,
    )
    .await;
    if asked.online
        && let Some(shown) = &mut shown
    {
        federation::reached(config, connect, shown).await;
    }
    printed(
        path,
        asked,
        (&unstood(config, findings), shown.as_ref()),
        out,
    )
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
    message: &Lines,
    reach: Option<String>,
    out: &mut dyn Write,
) -> Option<u8> {
    (asked.format == Format::Json).then(|| {
        let findings = Findings {
            mistakes: message.parts().to_vec(),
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
    fn a_test_message_is_named_by_its_link_else_by_its_id() {
        let facts = |message: Option<&str>, permalink: Option<&str>| Facts {
            message: message.map(ToOwned::to_owned),
            thread: None,
            permalink: permalink.map(ToOwned::to_owned),
        };
        assert_eq!(
            at(Some(&facts(Some("1"), Some("https://chat.example/p/1")))),
            ": https://chat.example/p/1"
        );
        assert_eq!(
            at(Some(&facts(Some("1"), Some("javascript:alert(1)")))),
            " as message 1, its destination answering no link"
        );
        assert_eq!(
            at(Some(&facts(Some("1"), None))),
            " as message 1, its destination answering no link"
        );
        assert_eq!(
            at(Some(&facts(None, None))),
            ", its destination answering no link or id"
        );
        assert_eq!(at(None), ", its destination answering no link or id");
    }

    #[test]
    fn a_gap_note_and_mistake_name_the_key_a_stand_in_holds_in_text_and_json() {
        let text = "version = 1\n[store]\nkind = \"sqlite\"\n[github_apps.herald]\nclient_id = \"<the App's client id>\"\nprivate_key = { secret = \"HERALD_APP_KEY\" }\n";
        let config = crate::loaded("herald.toml", text, &BTreeMap::new()).unwrap();
        let stand_in = config.unfilled[0].stand_in.clone().unwrap();
        let findings = Findings {
            gaps: vec![Gap {
                feature: format!("signing in through the GitHub App {stand_in}"),
                key: "github_apps.herald".to_owned(),
                why: format!("{stand_in} is installed on no account"),
                first_layer: None,
            }],
            notes: vec![format!("The App {stand_in} reads the repository.")],
            mistakes: vec![format!("The App {stand_in} is refused.")],
            unfilled: vec!["the line still to fill".to_owned()],
        };
        let shown = unstood(&config, findings);
        let app = "github_apps.herald.client_id, still to fill";
        let asked = |format| DoctorArgs {
            layer: Layer(Hosting::Actions),
            format,
            online: false,
            post: false,
            permissions: false,
            strict: false,
            job: None,
        };
        let mut out = Vec::new();
        printed("herald.toml", asked(Format::Text), (&shown, None), &mut out);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            format!(
                "herald.toml reads, its names resolve and its templates render.\nThe App {app} reads the repository.\ngithub_apps.herald: signing in through the GitHub App {app} cannot be served: {app} is installed on no account.\nthe line still to fill\nThe App {app} is refused.\n"
            )
        );
        let mut out = Vec::new();
        printed("herald.toml", asked(Format::Json), (&shown, None), &mut out);
        let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(
            report["gaps"][0]["feature"],
            format!("signing in through the GitHub App {app}")
        );
        assert_eq!(
            report["gaps"][0]["why"],
            format!("{app} is installed on no account")
        );
        assert_eq!(report["gaps"][0]["key"], "github_apps.herald");
        assert_eq!(
            report["notes"],
            serde_json::json!([format!("The App {app} reads the repository.")])
        );
        assert_eq!(
            report["mistakes"],
            serde_json::json!([format!("The App {app} is refused.")])
        );
        assert_eq!(
            report["unfilled"],
            serde_json::json!(["the line still to fill"])
        );
    }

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
