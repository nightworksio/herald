//! `herald import`: an old announcing setup read, mapped where it has an
//! equivalent and named where it has none, and written into the config
//! once confirmed, through the wizard's load-before-write (ADR-0097). It
//! names each secret and writes no value anywhere but, under
//! `--store-secrets`, the forge's own secret store; it never removes the
//! old setup.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use herald_ports::{Scrubber, Secret};
use herald_sources_forge::Forge;
use tokio::io::{AsyncBufRead, AsyncBufReadExt as _};
use toml_edit::{DocumentMut, Item, value};

use self::hooks::{Held, Holding, Reading, Scope};
use self::mapped::{Bots, Chat, Imported, Needed, Place, Target, TeamsBot};
use self::stored::{Credential, Storing};
use crate::asking::{Asking, Question};
use crate::cli::RunForge;
use crate::init::written::{Kept, SCHEMA};
use crate::output::Scrubbing;
use crate::{Connect, DONE, STOPPED};

mod chat;
mod hooks;
mod mapped;
pub(crate) mod permits;
mod stored;
mod workflows;

/// What a forge's answer is called where it cannot be read.
const ANSWER: &str = "the forge's answer";

/// What every import ends with: the old setup is left as it was.
const COEXIST: &str = "your old setup still posts; switch it off after `herald doctor --online --post` passes, or each event posts twice";

/// The old setups `herald import` reads.
#[derive(Debug, clap::Subcommand)]
pub(crate) enum Importing {
    /// The GitHub app for Slack's or Teams' subscriptions of one channel:
    /// the `/github subscribe` and `/github unsubscribe` commands, or the
    /// output of `/github subscribe list features`, pasted on standard
    /// input and ended by an empty line.
    GithubChat(Box<Chatting>),
    /// A repository's, organization's or GitLab group's hooks, and a GitLab
    /// project's integrations, read with a read token.
    Webhooks(Box<Hooking>),
    /// The announcing steps of a forge's workflow files.
    Workflows(Box<Flowing>),
}

/// How an import writes.
#[derive(Debug, Clone, Copy, clap::Args)]
pub(crate) struct Writing {
    /// Print what it read, the config it would write and each secret it
    /// would store, by its name alone, and write and store nothing.
    #[arg(long, visible_alias = "dry-run")]
    pub(crate) print: bool,
    /// Write without asking.
    #[arg(long)]
    pub(crate) yes: bool,
}

/// The chat the GitHub app's subscriptions are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum ChatFrom {
    /// The GitHub app for Slack.
    Slack,
    /// The GitHub app for Microsoft Teams.
    Teams,
}

/// `herald import github-chat`'s flags.
#[derive(Debug, clap::Args)]
pub(crate) struct Chatting {
    /// The chat the subscriptions are in.
    #[arg(long, value_enum)]
    pub(crate) from: ChatFrom,
    /// The channel's id: a Slack channel's, such as `C0123456789`, or a
    /// Teams channel's or chat's, such as `19:…@thread.tacv2`.
    #[arg(long)]
    pub(crate) channel: Option<String>,
    /// The Teams bot's Microsoft App ID.
    #[arg(long)]
    pub(crate) app_id: Option<String>,
    /// The id or domain of the Microsoft Entra tenant the Teams bot's app
    /// is registered in.
    #[arg(long)]
    pub(crate) tenant: Option<String>,
    /// The GitHub Enterprise Server's or GHE.com tenant's API base URL,
    /// where the subscriptions are of repositories there.
    #[arg(long)]
    pub(crate) api: Option<String>,
    #[command(flatten)]
    pub(crate) writing: Writing,
}

/// Whose hooks `herald import webhooks` reads.
#[derive(Debug, clap::Args)]
#[group(required = true, multiple = false)]
pub(crate) struct Scoped {
    /// The repository or project, by its path, such as `owner/name`.
    #[arg(long)]
    pub(crate) repo: Option<String>,
    /// The GitHub or Forgejo organization.
    #[arg(long)]
    pub(crate) org: Option<String>,
    /// The GitLab group, by its path.
    #[arg(long)]
    pub(crate) group: Option<String>,
}

/// `herald import webhooks`' flags.
#[derive(Debug, clap::Args)]
pub(crate) struct Hooking {
    /// The forge: github, gitlab or forgejo.
    #[arg(long, value_enum)]
    pub(crate) forge: RunForge,
    #[command(flatten)]
    pub(crate) scope: Scoped,
    /// The environment variable holding a token that reads the hooks.
    #[arg(long)]
    pub(crate) token_secret: String,
    /// The forge's API base URL, for GitHub Enterprise Server, GHE.com, or
    /// a self-managed GitLab or Forgejo.
    #[arg(long)]
    pub(crate) api: Option<String>,
    /// Store each hook's URL into the forge's own secret store: GitHub's
    /// Actions secrets, GitLab's CI/CD variables (masked) or Forgejo's
    /// Actions secrets.
    #[arg(long)]
    pub(crate) store_secrets: bool,
    /// On GitHub, the environment variables holding the App's id or client
    /// ID and its private key, whose token writes the secrets.
    #[arg(long, num_args = 2, value_names = ["ID", "KEY"])]
    pub(crate) app_secret: Vec<String>,
    /// On GitLab or Forgejo, the environment variable holding the token
    /// that writes the secrets.
    #[arg(long)]
    pub(crate) write_token_secret: Option<String>,
    /// Replace a secret of the same name that exists.
    #[arg(long)]
    pub(crate) replace: bool,
    #[command(flatten)]
    pub(crate) writing: Writing,
}

/// The forge whose workflow files are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum FlowForge {
    /// GitHub Actions, in `.github/workflows`.
    Github,
    /// Forgejo Actions, in `.forgejo/workflows`.
    Forgejo,
}

/// `herald import workflows`' flags.
#[derive(Debug, clap::Args)]
pub(crate) struct Flowing {
    /// The directory of workflow files: `.github/workflows` on GitHub and
    /// `.forgejo/workflows` on Forgejo where not given.
    #[arg(long)]
    pub(crate) dir: Option<String>,
    /// The forge they run on.
    #[arg(long, value_enum, default_value = "github")]
    pub(crate) forge: FlowForge,
    /// The repository they are in, by its path, such as `owner/name`.
    #[arg(long)]
    pub(crate) repo: Option<String>,
    /// The forge's API base URL, where it is not the public instance's.
    #[arg(long)]
    pub(crate) api: Option<String>,
    #[command(flatten)]
    pub(crate) writing: Writing,
}

/// What an import read and how it writes, before anything is written.
struct Read {
    imported: Imported,
    held: Vec<Held>,
    bots: (Option<TeamsBot>, Forge),
    storing: Option<Storing>,
    writing: Writing,
}

/// The import `asked` into the config at `path`, on a host whose
/// environment is `vars`, reaching the forge through `connect`, the
/// operator answering on `answers`, said on `out`.
///
/// # Errors
///
/// Where what it reads cannot be read, the config it would write does not
/// load, or the file cannot be written.
pub(crate) async fn importing(
    path: &str,
    asked: &Importing,
    (vars, connect): (&BTreeMap<String, String>, Connect<'_>),
    answers: &mut (dyn AsyncBufRead + Send + Unpin),
    out: &mut dyn Write,
) -> Result<u8, String> {
    let scrubber = herald_config::Log::default().scrubber();
    let out = &mut Scrubbing::new(out, scrubber.clone());
    let connector = connect
        .within(herald_ports::Outbound::STANDARD)
        .scrubbing(scrubber.clone());
    let writing = match asked {
        Importing::GithubChat(chatting) => chatting.writing,
        Importing::Webhooks(hooking) => hooking.writing,
        Importing::Workflows(flowing) => flowing.writing,
    };
    let mut asking = Asking {
        answers,
        out,
        yes: writing.yes,
    };
    let read = match asked {
        Importing::GithubChat(chatting) => chatted(chatting, &mut asking).await?,
        Importing::Webhooks(hooking) => hooked(hooking, vars, (&connector, &scrubber)).await?,
        Importing::Workflows(flowing) => flowed(flowing, &mut asking).await?,
    };
    finish(path, read, vars, (&connector, &scrubber), &mut asking).await
}

/// The subscriptions pasted on `asking`'s answers, posting to the channel
/// asked.
async fn chatted(chatting: &Chatting, asking: &mut Asking<'_>) -> Result<Read, String> {
    if !chatting.writing.yes {
        asking.say("Paste the /github subscribe commands, or the output of /github subscribe list features, then an empty line:");
    }
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        let read = asking
            .answers
            .read_line(&mut line)
            .await
            .unwrap_or_default();
        if read == 0 || line.trim().is_empty() {
            break;
        }
        lines.push(line);
    }
    let (chat, hint) = match chatting.from {
        ChatFrom::Slack => (Chat::Slack, "such as C0123456789"),
        ChatFrom::Teams => (Chat::Teams, "such as 19:…@thread.tacv2"),
    };
    let nonempty = |answer: &str| {
        (!answer.is_empty())
            .then(|| answer.to_owned())
            .ok_or_else(|| "answer it".to_owned())
    };
    let channel = asking
        .answer(
            question(
                &format!("The channel's id, {hint}"),
                "channel",
                chatting.channel.as_deref(),
            ),
            nonempty,
        )
        .await?;
    let teams = if chat == Chat::Teams {
        let app_id = asking
            .answer(
                question(
                    "The Teams bot's Microsoft App ID",
                    "app-id",
                    chatting.app_id.as_deref(),
                ),
                nonempty,
            )
            .await?;
        let tenant = asking
            .answer(
                question(
                    "The id or domain of the Microsoft Entra tenant the Teams bot's app is registered in",
                    "tenant",
                    chatting.tenant.as_deref(),
                ),
                nonempty,
            )
            .await?;
        Some(TeamsBot { app_id, tenant })
    } else {
        None
    };
    let place = Place {
        chat,
        bot: Some(channel),
        secret: None,
        key: "bot".to_owned(),
    };
    let imported = chat::imported(&lines, &place, chatting.api.as_deref())?;
    Ok(Read {
        imported,
        held: Vec::new(),
        bots: (teams, Forge::GitHub),
        storing: None,
        writing: chatting.writing,
    })
}

/// A question with no default.
const fn question<'q>(asked: &'q str, flag: &'q str, given: Option<&'q str>) -> Question<'q> {
    Question {
        asked,
        flag,
        given,
        default: None,
    }
}

/// The secret the environment `vars` sets for the variable `name`, named
/// by `flag` where it is unset, made known to `scrubber`.
fn secret(
    vars: &BTreeMap<String, String>,
    name: &str,
    flag: &str,
    scrubber: &Scrubber,
) -> Result<Secret, String> {
    let value = crate::var(vars, name)
        .ok_or_else(|| format!("{flag} names a variable the environment does not set"))?;
    let secret = Secret::new(name, value);
    scrubber.keep(&secret);
    Ok(secret)
}

/// The API base of `forge` at `given`, or its public instance's.
fn api_of(forge: Forge, given: Option<&str>) -> String {
    let public = match forge {
        Forge::GitHub => herald_wire::github::API,
        Forge::GitLab => herald_wire::gitlab::API,
        Forge::Forgejo => herald_wire::forgejo::API,
    };
    given.unwrap_or(public).trim_end_matches('/').to_owned()
}

/// The hooks `hooking` names, read through `connect`.
async fn hooked(
    hooking: &Hooking,
    vars: &BTreeMap<String, String>,
    (connect, scrubber): (Connect<'_>, &Scrubber),
) -> Result<Read, String> {
    let forge = hooking.forge.forge();
    let scoped = &hooking.scope;
    let scope = match (forge, &scoped.repo, &scoped.org, &scoped.group) {
        (_, Some(repo), _, _) => Scope::Repository(repo),
        (Forge::GitLab, _, Some(_), _) => {
            return Err(
                "--org names a GitHub or Forgejo organization; give --group on GitLab".to_owned(),
            );
        }
        (Forge::GitLab, _, _, Some(group)) => Scope::Owner(group),
        (_, _, Some(org), _) => Scope::Owner(org),
        (_, _, _, _) => {
            return Err("--group names a GitLab group; give --org on GitHub or Forgejo".to_owned());
        }
    };
    let (path, names, shape) = match scope {
        Scope::Repository(path) => (path, forge.names(), forge.shape()),
        Scope::Owner(path) if forge == Forge::GitLab => (
            path,
            forge.owners(),
            "a group's full path, such as group/subgroup",
        ),
        Scope::Owner(path) => (path, forge.owners(), "an organization's name"),
    };
    if !herald_core::path_of_names(path, names) {
        return Err(format!(
            "{path} is no path the forge takes; give it as {shape}"
        ));
    }
    let storing_flags =
        !hooking.app_secret.is_empty() || hooking.write_token_secret.is_some() || hooking.replace;
    if storing_flags && !hooking.store_secrets {
        return Err("--app-secret, --write-token-secret and --replace hold for --store-secrets; give it, or leave them out".to_owned());
    }
    let api = api_of(forge, hooking.api.as_deref());
    let storing = if hooking.store_secrets {
        let Scope::Repository(repository) = scope else {
            return Err(
                "--store-secrets writes into one repository's secrets; give --repo".to_owned(),
            );
        };
        let credential = match (
            forge,
            hooking.app_secret.as_slice(),
            &hooking.write_token_secret,
        ) {
            (Forge::GitHub, [id, key], None) => Credential::App {
                issuer: secret(vars, id, "--app-secret", scrubber)?
                    .expose()
                    .to_owned(),
                key: secret(vars, key, "--app-secret", scrubber)?,
            },
            (Forge::GitHub, _, _) => {
                return Err(format!(
                    "--store-secrets on GitHub writes with a GitHub App: give --app-secret with the variables holding its id and its private key, and no --write-token-secret; it mints {}",
                    permits::storing(forge)
                ));
            }
            (_, [], Some(name)) => {
                Credential::Token(secret(vars, name, "--write-token-secret", scrubber)?)
            }
            (_, _, _) => {
                return Err(format!(
                    "--store-secrets on GitLab or Forgejo writes with --write-token-secret, and no --app-secret; it must be {}",
                    permits::storing(forge)
                ));
            }
        };
        Some(Storing {
            forge,
            api: api.clone(),
            repository: repository.to_owned(),
            credential,
            replace: hooking.replace,
        })
    } else {
        None
    };
    let token = secret(vars, &hooking.token_secret, "--token-secret", scrubber)?;
    let reading = Reading {
        forge,
        api: &api,
        written_api: hooking.api.as_deref(),
        scope,
        token: &token,
        holding: storing.is_some(),
    };
    let (imported, held) = hooks::read(connect, &reading, scrubber).await?;
    Ok(Read {
        imported,
        held,
        bots: (None, forge),
        storing,
        writing: hooking.writing,
    })
}

/// The workflow files `flowing` names, for the repository asked.
async fn flowed(flowing: &Flowing, asking: &mut Asking<'_>) -> Result<Read, String> {
    let (forge, kind, dir) = match flowing.forge {
        FlowForge::Github => (Forge::GitHub, "github", ".github/workflows"),
        FlowForge::Forgejo => (Forge::Forgejo, "forgejo", ".forgejo/workflows"),
    };
    let dir = flowing.dir.as_deref().unwrap_or(dir);
    let unread = |error: std::io::Error| format!("{dir} could not be read: {error}");
    let mut entries = tokio::fs::read_dir(dir).await.map_err(unread)?;
    let mut names = Vec::new();
    while let Some(entry) = entries.next_entry().await.map_err(unread)? {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "yml" || extension == "yaml")
        {
            names.push(path);
        }
    }
    names.sort();
    let mut files = Vec::new();
    for path in &names {
        files.push((file_name(path), workflows::read(path).await?));
    }
    let remote = crate::init::remote::of(Path::new(dir));
    let shaped = |answer: &str| {
        herald_core::path_of_names(answer, forge.names())
            .then(|| answer.to_owned())
            .ok_or_else(|| format!("give the repository as {}", forge.shape()))
    };
    let repository = asking
        .answer(
            Question {
                asked: &format!("The repository the workflows are in, as {}", forge.shape()),
                flag: "repo",
                given: flowing.repo.as_deref(),
                default: remote.map(|remote| remote.path),
            },
            shaped,
        )
        .await?;
    let target = Target {
        forge: kind,
        repository: Some(repository),
        owner: None,
        api: flowing.api.clone(),
    };
    let imported = workflows::imported(&files, &target);
    Ok(Read {
        imported,
        held: Vec::new(),
        bots: (None, forge),
        storing: None,
        writing: flowing.writing,
    })
}

/// Whether `need` is a webhook's URL that `held` holds for its place, so
/// `--store-secrets` stores it.
fn storable(need: &Needed, held: &[Held]) -> bool {
    need.webhook
        && held
            .iter()
            .any(|held| held.key == need.place && !matches!(held.holding, Holding::Unstorable(_)))
}

/// The name of the file at `path`.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What `read` writes into the config at `path`, said, then printed, or
/// written once confirmed and each secret stored where asked.
async fn finish(
    path: &str,
    read: Read,
    vars: &BTreeMap<String, String>,
    (connect, scrubber): (Connect<'_>, &Scrubber),
    asking: &mut Asking<'_>,
) -> Result<u8, String> {
    let Read {
        imported,
        held,
        bots: (teams, forge),
        storing,
        writing,
    } = read;
    for told in &imported.told {
        asking.say(&told.to_string());
    }
    if imported.feeds.is_empty() {
        asking.say("Nothing maps to what herald announces; nothing was written.");
        return Ok(STOPPED);
    }
    let existing = match tokio::fs::read_to_string(path).await {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("{path} could not be read: {error}")),
    };
    let mut document = match &existing {
        Some(text) => crate::edited::document(text)?,
        None => first(&imported, forge),
    };
    let needed = mapped::written(
        &mut document,
        &imported,
        Bots {
            teams: teams.as_ref(),
        },
    )?;
    let text = match existing {
        Some(_) => document.to_string(),
        None => format!("{SCHEMA}\n{document}"),
    };
    crate::loaded(path, &text, vars).map_err(|why| format!("{why}\nNothing was written."))?;
    asking.say("");
    let _ = write!(asking.out, "{text}");
    let storable = |need: &Needed| storable(need, &held);
    if writing.print {
        if let Some(storing) = &storing {
            let kept = match storing.forge {
                Forge::GitLab => "a masked CI/CD variable",
                Forge::GitHub | Forge::Forgejo => "an Actions secret",
            };
            for need in needed.iter().filter(|need| storable(need)) {
                asking.say(&format!(
                    "would store {} as {kept} of {}",
                    need.secret, storing.repository
                ));
            }
        }
        return Ok(DONE);
    }
    if !asking
        .confirmed(&format!("Write the import into {path}?"))
        .await
    {
        asking.say("Nothing was written.");
        return Ok(STOPPED);
    }
    if Path::new(path).exists() {
        crate::rewrite(path, text)?;
    } else {
        crate::created(path, &text)?;
    }
    asking.say(&format!("Wrote the import into {path}."));
    let mut stored_secrets = Vec::new();
    if let Some(storing) = &storing {
        stored_secrets = needed
            .iter()
            .filter(|need| storable(need))
            .map(|need| need.secret.clone())
            .collect();
        for line in stored::stored(connect, storing, held, &needed, scrubber).await? {
            asking.say(&line);
        }
    }
    for need in needed
        .iter()
        .filter(|need| !stored_secrets.contains(&need.secret))
    {
        asking.say(&format!(
            "Set the secret {} to {}.",
            need.secret,
            shown(need)
        ));
    }
    asking.say(&format!("{}.", capitalised(COEXIST)));
    Ok(DONE)
}

/// Where the value of `need` is found.
fn shown(need: &Needed) -> String {
    if need.webhook {
        format!(
            "the URL shown on {}'s page in the forge's settings, or the one your old setup reads",
            need.place
        )
    } else {
        "the bot's credential, as herald's setup page for its chat says".to_owned()
    }
}

/// `text` starting with a capital.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A first config for `imported` on `forge`: its version, and the store
/// a first run picks for it (ADR-0091 decision 4).
fn first(imported: &Imported, forge: Forge) -> DocumentMut {
    let reads_back = imported.feeds.iter().all(|feed| feed.place.bot.is_some());
    let mut document = DocumentMut::new();
    document.insert("version", value(1));
    document.insert(
        "store",
        Item::Table(Kept::picked(forge, reads_back).table()),
    );
    document
}

#[cfg(test)]
mod tests;
