//! `herald init`: a first run's wizard (ADR-0091). It asks the forge, the
//! repository, the chat and the chat's own questions, and where herald
//! runs, each also a flag with its default chosen; picks the store; writes
//! `herald.toml` and the forge's workflow once confirmed, never over a file
//! that exists; and offers one test post. It names each secret, never
//! writes a credential's value, and reads one for the test post alone.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use herald_compose::{GITHUB_TOKEN, Hosting};
use herald_config::{Config, Preset, SHIPPED};
use herald_core::Address;
use herald_kinds::{Answer, FirstRun, Variant, Written};
use herald_ports::Secret;
use herald_sources_forge::Forge;
use tokio::io::AsyncBufRead;

use self::remote::Remote;
pub(crate) use self::tested::Trying;
use self::trigger::Trigger;
use self::workflow::{
    Ci, GITLAB_CI, RELEASED, Released, UNIMAGED, Workflow, checkout, labelled, pinnable,
};
use self::written::{First, Kept, STORE_KEY, STORE_TOKEN};
use crate::actions_policy::{Run, herald_action, judged, unknown};
use crate::asking::{Asking, NONE, Question};
use crate::cli::CONFIG;
use crate::{DONE, STOPPED};

pub(crate) mod made;
pub(crate) mod remote;
mod tested;
mod trigger;
pub(crate) mod workflow;
pub(crate) mod written;

/// herald's page on making each credential a first run names.
const GUIDE: &str = concat!(herald_core::repository!(), "/blob/main/.docs/first-run.md");

/// The preset a first run announces with where none is chosen.
const ANNOUNCED: &str = "herald:announce-releases";

/// The parameters a first run gives each preset it adopts.
const GIVEN: [&str; 2] = ["destination", "sources"];

/// Why `--store-token` was given where no branch store is picked.
const TOKENLESS: &str = "--store-token names the token of a Forgejo or GitLab repository's records branch, which herald picks there for a way into a chat that cannot read its posts back; leave it out";

/// Why `--action`, `--runs-on` or `--trigger` was given where no workflow
/// is written.
const UNWORKFLOWED: &str = "--action, --runs-on and --trigger hold for the workflow init writes; leave them out with --runs none";

/// Why `--host` was given where a workflow is written.
const HOSTED: &str = "--host names the host herald runs on where no workflow runs it; give --runs none, or leave it out";

/// The host a first run that writes no workflow names where none is given.
const HOST: Hosting = Hosting::Server;

/// The hosts herald's Action deploys from a release's archive (ADR-0136).
const DEPLOYED: [Hosting; 2] = [Hosting::Worker, Hosting::Deno];

/// herald's page on deploying a host from its Action.
const DEPLOYING: &str = concat!(
    herald_core::repository!(),
    "/blob/main/deploy/README.md#from-the-action"
);

/// The answers given as flags; each question none answers is asked.
#[derive(Debug, clap::Args)]
pub(crate) struct Answers {
    /// The forge the repository is on: github, gitlab or forgejo.
    #[arg(long)]
    pub(crate) forge: Option<String>,
    /// The repository, by its path on the forge, such as owner/name.
    #[arg(long)]
    pub(crate) repository: Option<String>,
    /// The forge's API base URL, or "none" for its public instance's.
    #[arg(long)]
    pub(crate) api: Option<String>,
    /// The kind of chat it announces to.
    #[arg(long)]
    pub(crate) chat: Option<String>,
    /// The way into the chat, such as webhook or bot.
    #[arg(long)]
    pub(crate) variant: Option<String>,
    /// An answer to one of the chat's own questions, as KEY=VALUE, once
    /// per question.
    #[arg(long = "with", value_name = "KEY=VALUE")]
    pub(crate) with: Vec<String>,
    /// A preset it announces with, once per preset; "none" for none.
    #[arg(long)]
    pub(crate) announce: Vec<String>,
    /// The name of the secret holding a token that may write to the
    /// Forgejo or GitLab repository's records branch; never the token.
    #[arg(long)]
    pub(crate) store_token: Option<String>,
    /// Where herald runs: the forge's own CI, for which a workflow is
    /// written, or "none".
    #[arg(long)]
    pub(crate) runs: Option<String>,
    /// The commit of herald's Action the workflow is pinned to, by its
    /// full id; a release build's own commit where not given.
    #[arg(long)]
    pub(crate) action: Option<String>,
    /// The runner label the workflow's job runs on.
    #[arg(long)]
    pub(crate) runs_on: Option<String>,
    /// What starts herald: release, each published release; dispatch,
    /// that and a start from the job that makes the release; job, an
    /// announce job printed for the release's workflow; or schedule, an
    /// hourly poll. Read from the repository's workflows where not given.
    #[arg(long)]
    pub(crate) trigger: Option<String>,
    /// The host herald runs on where no workflow runs it, as herald doctor
    /// --layer names it.
    #[arg(long)]
    pub(crate) host: Option<String>,
    /// Take the default of each question no flag answers, and write
    /// without asking; no test message is posted.
    #[arg(long)]
    pub(crate) yes: bool,
    /// Print the config in place of writing it.
    #[arg(long)]
    pub(crate) print: bool,
}

/// The first run of the config at `path`, as `asked` and the operator
/// answer, with the system's random generator for the store's key, its
/// test post as `trying` reads and posts it.
pub(crate) async fn initialising(
    path: &str,
    asked: &Answers,
    (answers, out): (&mut (dyn AsyncBufRead + Send + Unpin), &mut dyn Write),
    (random, trying): (impl FnOnce() -> Option<String>, &Trying<'_>),
) -> Result<u8, String> {
    if Path::new(path).exists() {
        return Err(format!(
            "{path} exists, so nothing was written: add to it with herald setup …, and judge it with herald doctor"
        ));
    }
    let directory = Path::new(path)
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let remote = remote::of(directory);
    let mut asking = Asking {
        answers,
        out,
        yes: asked.yes,
    };
    let (forge, repository, api) = sourced(remote.as_ref(), asked, &mut asking).await?;
    let runs = herald_compose::kinds().first_runs();
    let run = chat(&runs, asked, &mut asking).await?;
    let (variant, store) = way_in(run, forge, asked, &mut asking).await?;
    let keys = variant.written(&answered(run, variant, asked, &mut asking).await?);
    let presets = announced(asked, (&store, forge), &mut asking).await?;
    let store = kept((store, variant), asked, &mut asking).await?;
    let ran = ran((forge, directory), asked, RELEASED, &mut asking).await?;
    let triggered = match &ran {
        Ran::Workflow { ci, .. } => Some(
            trigger::triggered(
                (*ci, directory),
                asked.trigger.as_deref(),
                store == Kept::Markers,
                &mut asking,
            )
            .await?,
        ),
        Ran::Elsewhere(_) => None,
    };
    let first = First {
        forge,
        repository: &repository,
        api: api.as_deref(),
        kind: run.kind,
        keys: &keys,
        presets: &presets,
        store: &store,
    };
    let text = first.text();
    let config = crate::loaded(path, &text, trying.vars)
        .map_err(|why| format!("{why}\nNothing was written."))?;
    let secrets = first.secrets();
    let trigger = triggered.as_ref().map(|(trigger, _)| *trigger);
    let hosted = forge == Forge::GitHub
        && herald_wire::github::hosted(&herald_wire::github::api(api.as_deref()));
    let workflow = workflow(&ran, (path, &config), (&secrets, trigger, hosted));
    let mut files = vec![(path.to_owned(), text)];
    files.extend(
        workflow
            .as_ref()
            .filter(|workflow| workflow.written())
            .map(|workflow| {
                let file = directory.join(workflow.ci.file()).display().to_string();
                (file, workflow.text())
            }),
    );
    let enterprise = trigger::enterprise(forge, api.as_deref());
    let added = workflow
        .as_ref()
        .zip(triggered.as_ref())
        .and_then(|(workflow, (_, detected))| trigger::added(workflow, detected, enterprise));
    if asked.print {
        let _ = write!(asking.out, "{}", shown(&files));
        trigger::said(added.as_ref(), &mut asking);
        return Ok(DONE);
    }
    let vouched = asked.api.is_some() || !asking.yes;
    let allowed = allowed(
        (forge, api.as_deref(), &repository),
        (&ran, vouched),
        trying,
    )
    .await;
    let written = finish(
        &files,
        (&first, variant, &ran, &allowed),
        (trigger, added.as_ref()),
        random,
        &mut asking,
    )
    .await?;
    if written != DONE {
        return Ok(written);
    }
    Ok(tested::tried(&config, path, trying, &mut asking).await)
}

/// One of `offered`, each said on its own line where the operator is
/// asked.
async fn picked<T: Clone>(
    asking: &mut Asking<'_>,
    question: Question<'_>,
    offered: &[(&str, &str, T)],
) -> Result<T, String> {
    if question.given.is_none() && !asking.yes {
        for (name, described, _) in offered {
            asking.say(&format!("  {name}: {described}"));
        }
    }
    let names = offered
        .iter()
        .map(|(name, ..)| *name)
        .collect::<Vec<_>>()
        .join(", ");
    asking
        .answer(question, |answer| {
            offered
                .iter()
                .find(|(name, ..)| *name == answer)
                .map(|(.., value)| value.clone())
                .ok_or_else(|| format!("answer one of {names}"))
        })
        .await
}

/// What each forge is, as a first run offers it.
const fn described(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => "GitHub, a GitHub Enterprise Server or a GHE.com tenant",
        Forge::GitLab => "GitLab.com or a self-managed GitLab",
        Forge::Forgejo => "Codeberg or another Forgejo or Gitea",
    }
}

/// The forge, the repository and the API base asked, each defaulting to
/// what `remote` says.
async fn sourced(
    remote: Option<&Remote>,
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<(Forge, String, Option<String>), String> {
    if let Some(remote) = remote {
        asking.say(&format!(
            "The repository's origin is {} on {}.",
            remote.path, remote.host
        ));
    }
    let offered = Forge::ALL.map(|forge| (forge.kind(), described(forge), forge));
    let known = remote.and_then(|remote| Forge::at(&remote.host));
    let forge = picked(
        asking,
        Question {
            asked: "The forge the repository is on",
            flag: "forge",
            given: asked.forge.as_deref(),
            default: known.map(|forge| forge.kind().to_owned()),
        },
        &offered,
    )
    .await?;
    let repository = asking
        .answer(
            Question {
                asked: &format!("The repository, as {}", forge.shape()),
                flag: "repository",
                given: asked.repository.as_deref(),
                default: remote.map(|remote| remote.path.clone()),
            },
            |answer| {
                let names = answer.split('/').collect::<Vec<_>>();
                (forge.names().contains(&names.len()) && names.iter().all(|name| !name.is_empty()))
                    .then(|| answer.to_owned())
                    .ok_or_else(|| format!("give the repository as {}", forge.shape()))
            },
        )
        .await?;
    let host = remote
        .map(|remote| remote.host.as_str())
        .filter(|host| *host != forge.public_host());
    let public = forge.public_host();
    let api = asking
        .answer(
            Question {
                asked: &format!("The forge's API base URL; {NONE} for {public}'s"),
                flag: "api",
                given: asked.api.as_deref(),
                default: Some(host.map_or_else(|| NONE.to_owned(), |host| forge.api_at(host))),
            },
            |answer| match answer {
                NONE => Ok(None),
                _ if answer.starts_with("https://") => {
                    Ok(Some(answer.trim_end_matches('/').to_owned()))
                }
                _ => Err(format!(
                    "give the API's https:// base URL, or {NONE} for {public}'s"
                )),
            },
        )
        .await?;
    Ok((forge, repository, api))
}

/// The kind of chat asked, among the kinds this build sets up.
async fn chat<'r>(
    runs: &'r [FirstRun],
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<&'r FirstRun, String> {
    let offered = runs
        .iter()
        .map(|run| (run.kind, run.described, run))
        .collect::<Vec<_>>();
    picked(
        asking,
        Question {
            asked: "The chat it announces to",
            flag: "chat",
            given: asked.chat.as_deref(),
            default: runs.first().map(|run| run.kind.to_owned()),
        },
        &offered,
    )
    .await
}

/// The way into `run` asked, and the store picked for it.
async fn way_in(
    run: &FirstRun,
    forge: Forge,
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<(&'static Variant, Kept), String> {
    let offered = run
        .variants
        .iter()
        .map(|variant| {
            let store = Kept::picked(forge, variant.reads_back);
            (variant.name, variant.described, (variant, store))
        })
        .collect::<Vec<_>>();
    picked(
        asking,
        Question {
            asked: &format!("The way into {}", run.kind),
            flag: "variant",
            given: asked.variant.as_deref(),
            default: offered.first().map(|(name, ..)| (*name).to_owned()),
        },
        &offered,
    )
    .await
}

/// The answers to `variant`'s own questions, in its order, each taken from
/// its `--with` where given.
async fn answered(
    run: &FirstRun,
    variant: &Variant,
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<Vec<String>, String> {
    let asks = || {
        variant
            .asks
            .iter()
            .filter(|ask| !matches!(ask.answer, Answer::Fixed { .. }))
    };
    let keys = asks().map(|ask| ask.key).collect::<Vec<_>>().join(", ");
    let mut given = BTreeMap::new();
    for pair in &asked.with {
        let (key, answer) = pair
            .split_once('=')
            .and_then(|(key, answer)| {
                let known = asks().find(|ask| ask.key == key)?;
                Some((known.key, answer))
            })
            .ok_or_else(|| {
                format!(
                    "--with: an unknown key or no KEY=VALUE; the {} {} asks {keys}",
                    run.kind, variant.name
                )
            })?;
        if given.insert(key, answer).is_some() {
            return Err(format!("--with {key}: give it once"));
        }
    }
    let mut answers = Vec::new();
    for ask in variant.asks {
        let shown = match ask.answer {
            Answer::Fixed { value } => {
                answers.push(value.to_owned());
                continue;
            }
            Answer::Secret { .. } => ask.asked.to_owned(),
            Answer::Text => format!("{}, such as {}", ask.asked, ask.example),
            Answer::Choice { .. } => format!("{}: {}", ask.asked, ask.example),
        };
        let flag = format!("with {}", ask.key);
        let answer = asking
            .answer(
                Question {
                    asked: &shown,
                    flag: &flag,
                    given: given.get(ask.key).copied(),
                    default: ask.answer.default().map(ToOwned::to_owned),
                },
                |answer| ask.answer.checked(answer).map(|()| answer.to_owned()),
            )
            .await?;
        answers.push(answer);
    }
    Ok(answers)
}

/// The presets asked, among those whose every required parameter a first
/// run gives; on the markers `store`, none holding a rule or a report,
/// which `herald poll` runs from cursors that store does not keep, the
/// store a first run picks on `forge` that keeps them named.
async fn announced(
    asked: &Answers,
    (store, forge): (&Kept, Forge),
    asking: &mut Asking<'_>,
) -> Result<Vec<&'static Preset>, String> {
    let offered = SHIPPED
        .iter()
        .filter(|preset| {
            preset
                .parameters
                .iter()
                .all(|parameter| !parameter.required || GIVEN.contains(&parameter.key))
        })
        .collect::<Vec<_>>();
    if asked.announce.is_empty() && !asking.yes {
        for preset in &offered {
            asking.say(&format!("  {}: {}", preset.name, preset.described));
        }
    }
    let names = asking
        .list(
            Question {
                asked: "The presets it announces with",
                flag: "announce",
                given: None,
                default: None,
            },
            &asked.announce,
            &[ANNOUNCED.to_owned()],
        )
        .await?;
    let mut chosen: Vec<&'static Preset> = Vec::new();
    for name in &names {
        let preset = offered
            .iter()
            .find(|preset| preset.name == name.as_str())
            .ok_or_else(|| {
                let listed = offered
                    .iter()
                    .map(|preset| preset.name)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("--announce: a preset a first run does not adopt; it adopts {listed}")
            })?;
        if *store == Kept::Markers && polled(preset) {
            return Err(format!(
                "--announce: {} holds a rule or a report, which herald poll runs from cursors, and the markers store keeps none; leave it out, or answer a way in whose store keeps cursors, as {} does",
                preset.name,
                Kept::picked(forge, false).kind()
            ));
        }
        if !chosen.iter().any(|was| was.name == preset.name) {
            chosen.push(preset);
        }
    }
    Ok(chosen)
}

/// Whether `preset` holds a rule or a report.
fn polled(preset: &Preset) -> bool {
    preset
        .tables
        .parse::<toml::Table>()
        .is_ok_and(|tables| tables.contains_key("rules") || tables.contains_key("reports"))
}

/// `store`, picked for `variant`, said with why on one line, a branch's
/// token named as asked.
async fn kept(
    (store, variant): (Kept, &Variant),
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<Kept, String> {
    if asked.store_token.is_some() && !matches!(store, Kept::Branch { .. }) {
        return Err(TOKENLESS.to_owned());
    }
    let store = match store {
        Kept::Markers => {
            asking.say(&format!(
                "The {} reads its posts back, so the markers store keeps \"sent once\" in them and needs nothing.",
                variant.name
            ));
            Kept::Markers
        }
        Kept::ActionsCache => {
            asking.say(&format!(
                "A {} cannot read its posts back, so herald keeps its records in the GitHub Actions cache, sealed with a key init makes.",
                variant.name
            ));
            Kept::ActionsCache
        }
        Kept::Branch { kind, token } => {
            let secret = Answer::Secret {
                default: STORE_TOKEN,
            };
            let token = asking
                .answer(
                    Question {
                        asked: "The secret that holds a token that may write to the repository's herald-state branch",
                        flag: "store-token",
                        given: asked.store_token.as_deref(),
                        default: Some(token),
                    },
                    |answer| secret.checked(answer).map(|()| answer.to_owned()),
                )
                .await?;
            asking.say(&format!(
                "A {} cannot read its posts back, so herald keeps its records on the repository's herald-state branch, sealed with a key init makes.",
                variant.name
            ));
            Kept::Branch { kind, token }
        }
    };
    Ok(store)
}

/// Where `forge` keeps a secret named `name`.
fn kept_as(forge: Forge, name: &str) -> String {
    match forge {
        Forge::GitHub => format!("a repository secret (gh secret set {name})"),
        Forge::GitLab => "a masked CI/CD variable".to_owned(),
        Forge::Forgejo => "a repository secret".to_owned(),
    }
}

/// Where herald runs, as a first run answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ran {
    /// On the forge's own CI, by the workflow init writes.
    Workflow {
        /// The CI.
        ci: Ci,
        /// The commit of herald's Action it is pinned to.
        commit: String,
        /// The release of herald that commit is, where it is one.
        release: Option<&'static str>,
        /// The runner label its job runs on.
        runner: String,
    },
    /// On a host of its own, for which no workflow is written.
    Elsewhere(Hosting),
}

/// Where herald runs, asked on `forge` for the repository in `directory`:
/// the forge's own CI, by a workflow pinned to a commit of herald's Action,
/// `released` where this herald is a release build; or a host of its own.
async fn ran(
    (forge, directory): (Forge, &Path),
    asked: &Answers,
    released: Option<Released>,
    asking: &mut Asking<'_>,
) -> Result<Ran, String> {
    let Some(ci) = ci((forge, directory), asked, asking).await? else {
        if asked.action.is_some() || asked.runs_on.is_some() || asked.trigger.is_some() {
            return Err(UNWORKFLOWED.to_owned());
        }
        let hosts = Hosting::ALL.map(|host| (host.name(), host.description(), host));
        let host = picked(
            asking,
            Question {
                asked: "The host herald runs on",
                flag: "host",
                given: asked.host.as_deref(),
                default: Some(HOST.name().to_owned()),
            },
            &hosts,
        )
        .await?;
        return Ok(Ran::Elsewhere(host));
    };
    if asked.host.is_some() {
        return Err(HOSTED.to_owned());
    }
    pinned(ci, asked, released, asking).await
}

/// The forge's own CI, where the operator runs herald on it, asked on
/// `forge` for the repository in `directory`, whose workflow file must not
/// exist unless the files are only printed.
async fn ci(
    (forge, directory): (Forge, &Path),
    asked: &Answers,
    asking: &mut Asking<'_>,
) -> Result<Option<Ci>, String> {
    let own = Ci::of(forge);
    let mut offered: Vec<(&str, &str)> = own
        .map(|ci| (ci.name(), ci.described()))
        .into_iter()
        .collect();
    offered.push((NONE, "no workflow; herald runs on a host of its own"));
    if asked.runs.is_none() && !asking.yes {
        for (name, described) in &offered {
            asking.say(&format!("  {name}: {described}"));
        }
        if own.is_none() {
            asking.say(&format!("  {GITLAB_CI}: {UNIMAGED}"));
        }
    }
    let names = offered
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ");
    asking
        .answer(
            Question {
                asked: "Where herald runs",
                flag: "runs",
                given: asked.runs.as_deref(),
                default: Some(own.map_or(NONE, Ci::name).to_owned()),
            },
            |answer| match answer {
                NONE => Ok(None),
                GITLAB_CI if own.is_none() => Err(UNIMAGED.to_owned()),
                _ => {
                    let ci = own
                        .filter(|ci| ci.name() == answer)
                        .ok_or_else(|| format!("answer one of {names}"))?;
                    if !asked.print && directory.join(ci.file()).exists() {
                        return Err(format!(
                            "{} exists, so init writes no workflow over it; --print prints the one it would write, or give --runs none",
                            ci.file()
                        ));
                    }
                    Ok(Some(ci))
                }
            },
        )
        .await
}

/// The workflow on `ci` asked: the commit of herald's Action it is pinned
/// to, `released`'s where none is given, and the runner label its job
/// runs on.
async fn pinned(
    ci: Ci,
    asked: &Answers,
    released: Option<Released>,
    asking: &mut Asking<'_>,
) -> Result<Ran, String> {
    let commit = asking
        .answer(
            Question {
                asked: "The commit of nightworksio/herald its Action is pinned to",
                flag: "action",
                given: asked.action.as_deref(),
                default: released.map(|release| release.commit.to_owned()),
            },
            |answer| {
                pinnable(answer).then(|| answer.to_owned()).ok_or_else(|| {
                    "give the commit by its full 40-character lowercase id".to_owned()
                })
            },
        )
        .await?;
    let runner = asking
        .answer(
            Question {
                asked: "The runner label its job runs on",
                flag: "runs-on",
                given: asked.runs_on.as_deref(),
                default: Some(ci.runner().to_owned()),
            },
            |answer| {
                labelled(answer)
                    .then(|| answer.to_owned())
                    .ok_or_else(|| "give one label of letters, digits, '-', '_' and '.'".to_owned())
            },
        )
        .await?;
    let release = released
        .filter(|release| release.commit == commit)
        .map(|release| release.tag);
    Ok(Ran::Workflow {
        ci,
        commit,
        release,
        runner,
    })
}

/// The workflow `ran` runs for the config at `path`, started as `trigger`
/// says, on a forge GitHub itself runs where `hosted`: it polls where
/// `config` holds a rule or a report, and passes each of `secrets`.
fn workflow<'a>(
    ran: &'a Ran,
    (path, config): (&'a str, &Config),
    (secrets, trigger, hosted): (&'a [&'a str], Option<Trigger>, bool),
) -> Option<Workflow<'a>> {
    let (
        Ran::Workflow {
            ci,
            commit,
            release,
            runner,
        },
        Some(trigger),
    ) = (ran, trigger)
    else {
        return None;
    };
    let name = Path::new(path)
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .filter(|name| *name != CONFIG);
    Some(Workflow {
        ci: *ci,
        commit,
        release: *release,
        runner,
        config: name,
        secrets,
        polls: !config.rules.is_empty() || !config.reports.is_empty(),
        trigger,
        hosted,
    })
}

/// `files`, each a path and its text, as shown: one alone as its text,
/// several each under a line naming it.
fn shown(files: &[(String, String)]) -> String {
    match files {
        [(_, text)] => text.clone(),
        _ => files
            .iter()
            .map(|(path, text)| format!("==> {path} <==\n{text}"))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

/// What the Actions settings of `repository` on `forge`, at `api` or the
/// forge's own, say of the actions the GitHub workflow `ran` names, read
/// with the token in `trying`'s `GITHUB_TOKEN`: a line each (ADR-0117).
/// The token goes to GitHub's own API, a GHE.com tenant's, or an `api` the
/// operator `vouched` for by `--api` or by answering its question; any
/// other `api` is left unread.
async fn allowed(
    (forge, api, repository): (Forge, Option<&str>, &str),
    (ran, vouched): (&Ran, bool),
    trying: &Trying<'_>,
) -> Vec<String> {
    let Ran::Workflow {
        ci: Ci::Actions,
        commit,
        ..
    } = ran
    else {
        return Vec::new();
    };
    let token = crate::var(trying.vars, GITHUB_TOKEN).map(|token| Secret::new(GITHUB_TOKEN, token));
    let (action, pin) = checkout().split_once('@').unwrap_or_default();
    let runs = [
        Run {
            action: herald_action(),
            reference: Some(commit.as_str()),
        },
        Run {
            action,
            reference: pin.split_whitespace().next(),
        },
    ];
    let findings = match api {
        None => {
            judged(
                trying.connect,
                (&forge.api_at(forge.public_host()), repository),
                token,
                &runs,
            )
            .await
        }
        Some(api)
            if vouched
                || Address::parse(api)
                    .is_some_and(|address| Forge::at(address.host()) == Some(Forge::GitHub)) =>
        {
            judged(trying.connect, (api, repository), token, &runs).await
        }
        Some(api) => unknown(
            repository,
            &runs,
            &format!(
                "{GITHUB_TOKEN} goes to {api} only where --api names it; give --api to read them"
            ),
        ),
    };
    findings
        .notes
        .into_iter()
        .chain(findings.mistakes)
        .collect()
}

/// `files`, the config first, shown, then what the repository's Actions
/// settings say of the workflow's actions, `allowed`; then each file
/// written to its path once confirmed, with each secret `first` names
/// said: its name, where the forge keeps it and how it is made; then how
/// herald runs, as `ran` and `trigger` say, and what the operator adds to
/// the release's workflow.
async fn finish(
    files: &[(String, String)],
    (first, variant, ran, allowed): (&First<'_>, &Variant, &Ran, &[String]),
    (trigger, added): (Option<Trigger>, Option<&(String, String)>),
    random: impl FnOnce() -> Option<String>,
    asking: &mut Asking<'_>,
) -> Result<u8, String> {
    asking.say("");
    let _ = write!(asking.out, "{}", shown(files));
    for line in allowed {
        asking.say(line);
    }
    let paths = files
        .iter()
        .map(|(path, _)| path.as_str())
        .collect::<Vec<_>>();
    let path = paths.first().copied().unwrap_or_default();
    if !asking
        .confirmed(&format!("Write {}?", paths.join(" and ")))
        .await
    {
        asking.say("Nothing was written.");
        return Ok(STOPPED);
    }
    let key = if first.store.sealed() {
        Some(random().ok_or(
            "the system's random generator failed, so no store key was made; nothing was written",
        )?)
    } else {
        None
    };
    made(files).await?;
    for (path, text) in files {
        crate::created(path, text)?;
        asking.say(&format!("Wrote {path}."));
    }
    said(first, variant, key.as_deref(), asking);
    match ran {
        Ran::Workflow { .. } => {
            if let Some(trigger) = trigger {
                asking.say(&trigger::started(trigger, &paths.join(" and ")));
            }
            asking.say(&format!(
                "herald --config {path} doctor names anything it still lacks."
            ));
            trigger::said(added, asking);
        }
        Ran::Elsewhere(host) => {
            asking.say(&format!(
                "herald --config {path} doctor --layer {} names what the {} host serves and anything it still lacks there.",
                host.name(),
                host.name()
            ));
            if DEPLOYED.contains(host) && Ci::of(first.forge).is_some() {
                asking.say(&format!(
                    "herald's Action deploys the {} host from a release's attested archive with command: deploy and host: {}; {DEPLOYING} says how.",
                    host.name(),
                    host.name()
                ));
            }
        }
    }
    Ok(DONE)
}

/// The directory of each of `files` made where it is missing, or which
/// file's could not be, before any file is written.
async fn made(files: &[(String, String)]) -> Result<(), String> {
    for (path, _) in files {
        let parent = Path::new(path).parent().unwrap_or(Path::new("."));
        if tokio::fs::create_dir_all(parent).await.is_err() {
            return Err(format!("{path} could not be written; nothing was written"));
        }
    }
    Ok(())
}

/// Each secret `first` names said: its name, where the forge keeps it and
/// how it is made; the store's `key` printed this once where one was made.
fn said(first: &First<'_>, variant: &Variant, key: Option<&str>, asking: &mut Asking<'_>) {
    let guide = format!("{GUIDE}#{}-{}", first.kind, variant.name);
    for written in first.keys {
        if let Written::Secret(name) = &written.value {
            asking.say(&format!(
                "Store {name} as {}; {guide} says how to make it.",
                kept_as(first.forge, name)
            ));
        }
    }
    if let Kept::Branch { kind, token } = first.store {
        asking.say(&format!(
            "Store {token} as {}; {GUIDE}#{kind} says how to make it and the branch.",
            kept_as(first.forge, token)
        ));
    }
    if let Some(key) = key {
        asking.say(&format!(
            "Store {STORE_KEY} as {}: it is the key below, which herald prints only this once.",
            kept_as(first.forge, STORE_KEY)
        ));
        asking.say(&format!("{STORE_KEY}={key}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_is_shown_as_its_text_and_several_each_under_its_path() {
        let file = |path: &str, text: &str| (path.to_owned(), text.to_owned());
        assert_eq!(shown(&[file("a.toml", "a = 1\n")]), "a = 1\n");
        assert_eq!(
            shown(&[file("a.toml", "a = 1\n"), file("b.yml", "b: 2\n")]),
            "==> a.toml <==\na = 1\n\n==> b.yml <==\nb: 2\n"
        );
    }

    const SENDS: FirstRun = FirstRun {
        kind: "mail",
        described: "mail",
        variants: &[Variant {
            name: "send",
            described: "it sends only",
            reads_back: false,
            asks: &[],
        }],
    };

    fn unanswered() -> Answers {
        Answers {
            forge: None,
            repository: None,
            api: None,
            chat: None,
            variant: None,
            with: Vec::new(),
            announce: Vec::new(),
            store_token: None,
            runs: None,
            action: None,
            runs_on: None,
            trigger: None,
            host: None,
            yes: true,
            print: false,
        }
    }

    #[test]
    fn a_release_build_pins_its_own_commit_and_release_unless_another_commit_is_given() {
        let released = Released {
            commit: "1f2e3d4c5b6a7980112233445566778899aabbcc",
            tag: "v0.1.0",
        };
        let mut out = Vec::new();
        let mut answers: &[u8] = b"";
        let mut asking = Asking {
            answers: &mut answers,
            out: &mut out,
            yes: true,
        };
        let mut asked = unanswered();
        let taken = pollster::block_on(pinned(Ci::Actions, &asked, Some(released), &mut asking));
        assert_eq!(
            taken,
            Ok(Ran::Workflow {
                ci: Ci::Actions,
                commit: released.commit.to_owned(),
                release: Some("v0.1.0"),
                runner: "ubuntu-latest".to_owned(),
            })
        );
        let other = "0a".repeat(20);
        asked.action = Some(other.clone());
        let taken = pollster::block_on(pinned(Ci::Actions, &asked, Some(released), &mut asking));
        assert_eq!(
            taken,
            Ok(Ran::Workflow {
                ci: Ci::Actions,
                commit: other,
                release: None,
                runner: "ubuntu-latest".to_owned(),
            })
        );
    }

    #[test]
    fn a_way_in_that_cannot_read_its_posts_back_keeps_its_records_in_its_forge_s_own_store() {
        let asked = unanswered();
        let mut out = Vec::new();
        let mut answers: &[u8] = b"";
        let mut asking = Asking {
            answers: &mut answers,
            out: &mut out,
            yes: true,
        };
        let branch = |kind| Kept::Branch {
            kind,
            token: STORE_TOKEN.to_owned(),
        };
        for (forge, store) in [
            (Forge::GitHub, Kept::ActionsCache),
            (Forge::Forgejo, branch("forgejo-branch")),
            (Forge::GitLab, branch("gitlab-branch")),
        ] {
            let taken = pollster::block_on(way_in(&SENDS, forge, &asked, &mut asking));
            assert_eq!(
                taken.map(|(variant, store)| (variant.name, store)),
                Ok(("send", store))
            );
        }
    }
}
