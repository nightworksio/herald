//! Whether a GitHub repository's Actions settings let a workflow run
//! herald's Action and the actions beside it, read for `herald init` and
//! `herald doctor --online` with the token in `GITHUB_TOKEN` (ADR-0117).
//! The repository's own settings are read first; where they cannot be, its
//! organization's are read and said, never taken for the repository's. A
//! mistake is said only where the settings plainly refuse an action; what
//! cannot be judged is said to be unknown, and why.

use std::collections::BTreeMap;
use std::path::Path;

use herald_compose::GITHUB_TOKEN;
use herald_config::Config;
use herald_core::{Address, status, unreserved};
use herald_flows::Findings;
use herald_ports::{Answered as _, Answering as _, Asking as _};
use herald_sources_forge::{Forge, ForgeSource};
use lunarlight_http::Method;
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::Connect;
use crate::connect::Connection;
use crate::init::workflow::Ci;

/// What GitHub's answers are read as.
const SETTINGS: &str = "the Actions settings";

/// The owners of the actions GitHub owns.
const GITHUB_OWNERS: [&str; 2] = ["actions", "github"];

/// What stands for a ref not known: no pattern names it literally, so a
/// pattern matches it only through a wildcard, and so matches every ref.
const ANY_REF: &str = "\u{0}";

/// The classic scope a token reading a repository's settings needs.
const REPOSITORY_SCOPE: &str = "repo";

/// The classic scope a token reading an organization's settings needs.
const ORGANIZATION_SCOPE: &str = "admin:org";

/// herald's Action, as a workflow names it: `owner/repository`.
pub(crate) fn herald_action() -> &'static str {
    herald_core::repository!()
        .strip_prefix("https://github.com/")
        .unwrap_or_default()
}

/// An action a workflow runs, by its `owner/repository`, at its ref where
/// that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run<'a> {
    /// The action, as `owner/repository`.
    pub(crate) action: &'a str,
    /// The ref it is named at, where known.
    pub(crate) reference: Option<&'a str>,
}

impl Run<'_> {
    /// The action's owner.
    fn owner(&self) -> &str {
        self.action.split('/').next().unwrap_or_default()
    }

    /// Whether GitHub owns it.
    fn github_owned(&self) -> bool {
        GITHUB_OWNERS
            .iter()
            .any(|owner| owner.eq_ignore_ascii_case(self.owner()))
    }

    /// It as a workflow names it.
    fn named(&self) -> String {
        self.reference.map_or_else(
            || self.action.to_owned(),
            |reference| format!("{}@{reference}", self.action),
        )
    }

    /// Whether `pattern` matches it at every ref it may be named at.
    fn matched_by(&self, pattern: &str) -> bool {
        globbed(
            pattern.as_bytes(),
            format!("{}@{}", self.action, self.reference.unwrap_or(ANY_REF)).as_bytes(),
        )
    }

    /// Whether `pattern` could match it at some ref or in some letter case.
    fn maybe_matched_by(&self, pattern: &str) -> bool {
        let pattern = pattern.to_ascii_lowercase();
        let action = self.action.to_ascii_lowercase();
        if pattern == action {
            return true;
        }
        match self.reference {
            Some(reference) => globbed(
                pattern.as_bytes(),
                format!("{action}@{}", reference.to_ascii_lowercase()).as_bytes(),
            ),
            None => reached(pattern.as_bytes(), format!("{action}@").as_bytes()).contains(&true),
        }
    }
}

/// What the settings say of one action.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    /// They allow it.
    Allowed,
    /// They plainly refuse it, as said.
    Refused(String),
    /// Whether they allow it is not known, as said.
    Unknown(String),
}

/// A repository's Actions settings, as GitHub answers them.
#[derive(Debug, Deserialize)]
struct Permissions {
    enabled: bool,
    #[serde(default)]
    allowed_actions: Option<String>,
    #[serde(default)]
    sha_pinning_required: bool,
}

/// An organization's Actions settings, as GitHub answers them.
#[derive(Debug, Deserialize)]
struct OwnerPermissions {
    enabled_repositories: String,
    #[serde(default)]
    allowed_actions: Option<String>,
}

/// The actions a `selected` policy allows, as GitHub answers them.
#[derive(Debug, Deserialize)]
struct Selected {
    #[serde(default, rename = "github_owned_allowed")]
    github_owned: bool,
    #[serde(default, rename = "verified_allowed")]
    verified: bool,
    #[serde(default, rename = "patterns_allowed")]
    patterns: Vec<String>,
}

/// `pattern`'s bytes, each as the state before it, and none for the state
/// past its end.
fn states(pattern: &[u8]) -> impl Iterator<Item = Option<u8>> + '_ {
    pattern
        .iter()
        .copied()
        .map(Some)
        .chain(std::iter::once(None))
}

/// `at`, each state after a `*` of `pattern` reached where the `*` is,
/// since it may match nothing.
fn closed(pattern: &[u8], mut at: Vec<bool>) -> Vec<bool> {
    let mut carried = false;
    for (state, wanted) in at.iter_mut().zip(states(pattern)) {
        *state |= carried;
        carried = *state && wanted == Some(b'*');
    }
    at
}

/// The states of `pattern`, `*` matching any run of bytes, reached once
/// `text` is read: the last is whether `pattern` matches `text` whole, and
/// any reached means some text beginning with `text` matches it.
fn reached(pattern: &[u8], text: &[u8]) -> Vec<bool> {
    let start = std::iter::once(true)
        .chain(std::iter::repeat_n(false, pattern.len()))
        .collect();
    text.iter().fold(closed(pattern, start), |at, byte| {
        let stayed = at
            .iter()
            .zip(states(pattern))
            .map(|(was, wanted)| *was && wanted == Some(b'*'));
        let moved = std::iter::once(false).chain(
            at.iter()
                .zip(pattern)
                .map(|(was, wanted)| *was && *wanted != b'*' && wanted == byte),
        );
        closed(
            pattern,
            stayed
                .zip(moved)
                .map(|(stayed, moved)| stayed || moved)
                .collect(),
        )
    })
}

/// Whether `pattern`, `*` matching any run of bytes, matches `text` whole.
fn globbed(pattern: &[u8], text: &[u8]) -> bool {
    reached(pattern, text).last().copied().unwrap_or_default()
}

/// What `selected` says of `run`.
fn verdict(selected: &Selected, run: Run<'_>) -> Verdict {
    let patterns = selected
        .patterns
        .iter()
        .map(|pattern| pattern.trim())
        .filter(|pattern| !pattern.is_empty());
    let (blocks, allows): (Vec<&str>, Vec<&str>) =
        patterns.partition(|pattern| pattern.starts_with('!'));
    let blocks = blocks
        .into_iter()
        .filter_map(|pattern| pattern.strip_prefix('!'))
        .collect::<Vec<_>>();
    if let Some(block) = blocks.iter().find(|block| run.matched_by(block)) {
        return Verdict::Refused(format!("their list blocks it with \"!{block}\""));
    }
    let quoted = |patterns: Vec<&&str>, prefix: &str| {
        patterns
            .iter()
            .map(|pattern| format!("\"{prefix}{pattern}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let doubted = blocks
        .iter()
        .filter(|block| run.maybe_matched_by(block))
        .collect::<Vec<_>>();
    if !doubted.is_empty() {
        return Verdict::Unknown(format!(
            "their list blocks {} at some refs or in some letter cases, which herald does not judge",
            quoted(doubted, "!")
        ));
    }
    if (run.github_owned() && selected.github_owned)
        || allows.iter().any(|allow| run.matched_by(allow))
    {
        return Verdict::Allowed;
    }
    let doubted = allows
        .iter()
        .filter(|allow| run.maybe_matched_by(allow))
        .collect::<Vec<_>>();
    if !doubted.is_empty() {
        return Verdict::Unknown(format!(
            "their list names it only in {}, which allow it at some refs or in some letter cases alone",
            quoted(doubted, "")
        ));
    }
    if selected.verified && !run.github_owned() {
        return Verdict::Unknown(format!(
            "their list allows the actions of the Marketplace's verified creators, and whether {} is one is not read",
            run.owner()
        ));
    }
    Verdict::Refused(if run.github_owned() {
        "they allow no GitHub-owned action, and their list names it in no pattern".to_owned()
    } else {
        "their list names it in no pattern".to_owned()
    })
}

/// What reads the settings: a connection to GitHub's REST API at `api`,
/// carrying `token`. Off GitHub's own API an action of another owner may
/// be held in the enterprise, as a copy of GitHub's.
struct Reader<'a> {
    http: &'a Connection,
    api: &'a str,
    token: &'a Secret<String>,
}

impl Reader<'_> {
    /// `T`, read at `path` under the API, a token needing `scope` to read
    /// it; or why it was not.
    async fn read<T: DeserializeOwned>(&self, path: &str, scope: &str) -> Result<T, String> {
        let request = herald_wire::github::headed(lunarlight_http::Request::new(
            Method::Get,
            SecretText::plain(format!("{}/{path}", self.api)),
        ))
        .bearing(self.token.clone());
        let answer = self
            .http
            .answer(request)
            .await
            .map_err(|error| format!("GitHub could not be asked: {error}"))?;
        match answer.status {
            status::OK => herald_wire::read(SETTINGS, herald_wire::PARSE_LIMIT, answer.whole())
                .map_err(|error| format!("GitHub's answer could not be read: {error}")),
            status::UNAUTHORIZED | status::FORBIDDEN | status::NOT_FOUND => Err(format!(
                "GitHub answered {}: the token may not read them, which takes a classic token's {scope} scope",
                answer.status
            )),
            other => Err(format!("GitHub answered {other}")),
        }
    }

    /// What `allowed_actions`, read at `whose` path, says of each of
    /// `runs`, those settings belonging to `owner`.
    async fn verdicts(
        &self,
        (whose, scope, owner): (&str, &str, &str),
        allowed_actions: Option<&str>,
        runs: &[Run<'_>],
    ) -> Vec<Verdict> {
        match allowed_actions {
            Some("all") => vec![Verdict::Allowed; runs.len()],
            Some("local_only") => runs
                .iter()
                .map(|run| {
                    let local =
                        format!("they allow only the actions of {owner} and its enterprise");
                    if run.owner().eq_ignore_ascii_case(owner) {
                        Verdict::Allowed
                    } else if self.api == herald_wire::github::API {
                        Verdict::Refused(local)
                    } else {
                        Verdict::Unknown(format!(
                            "{local}, and whether {} is held there is not read",
                            run.action
                        ))
                    }
                })
                .collect(),
            Some("selected") => {
                let read = self
                    .read::<Selected>(
                        &format!("{whose}/actions/permissions/selected-actions"),
                        scope,
                    )
                    .await;
                match read {
                    Ok(selected) => runs.iter().map(|run| verdict(&selected, *run)).collect(),
                    Err(why) => vec![
                        Verdict::Unknown(format!(
                            "their list of allowed actions could not be read: {why}"
                        ));
                        runs.len()
                    ],
                }
            }
            other => vec![
                Verdict::Unknown(format!(
                    "GitHub names their allowed actions {}, which herald does not judge",
                    other.unwrap_or("not at all")
                ));
                runs.len()
            ],
        }
    }
}

/// Each of `runs` named, joined.
fn names(runs: &[Run<'_>]) -> String {
    runs.iter()
        .map(Run::named)
        .collect::<Vec<_>>()
        .join(" and ")
}

/// The findings of `verdicts` on `runs`, the settings of `repository`.
fn said(repository: &str, runs: &[Run<'_>], verdicts: Vec<Verdict>) -> Findings {
    let mut findings = Findings::default();
    let mut allowed = Vec::new();
    for (run, verdict) in runs.iter().zip(verdicts) {
        match verdict {
            Verdict::Allowed => allowed.push(*run),
            Verdict::Refused(why) => findings.mistakes.push(format!(
                "{repository}'s Actions settings refuse {}: {why}, so a workflow naming it fails at its start; allow it in the repository's or its organization's Actions settings, as with the pattern {}@*.",
                run.named(),
                run.action
            )),
            Verdict::Unknown(why) => findings.notes.push(format!(
                "Whether {repository}'s Actions settings allow {} is unknown: {why}.",
                run.named()
            )),
        }
    }
    if !allowed.is_empty() {
        findings.notes.insert(
            0,
            format!("{repository}'s Actions settings allow {}.", names(&allowed)),
        );
    }
    findings
}

/// What `owner`'s organization's settings say of `runs`, as a clause,
/// where they can be read.
async fn owner_said(reader: &Reader<'_>, owner: &str, runs: &[Run<'_>]) -> Option<String> {
    let whose = format!("orgs/{}", unreserved(owner));
    let permissions = reader
        .read::<OwnerPermissions>(&format!("{whose}/actions/permissions"), ORGANIZATION_SCOPE)
        .await
        .ok()?;
    if permissions.enabled_repositories == "none" {
        return Some(format!(
            "its organization {owner}'s settings turn GitHub Actions off for every repository"
        ));
    }
    let verdicts = reader
        .verdicts(
            (&whose, ORGANIZATION_SCOPE, owner),
            permissions.allowed_actions.as_deref(),
            runs,
        )
        .await;
    let told = runs
        .iter()
        .zip(verdicts)
        .map(|(run, verdict)| match verdict {
            Verdict::Allowed => format!("allow {}", run.named()),
            Verdict::Refused(why) => format!("refuse {}, as {why}", run.named()),
            Verdict::Unknown(why) => format!("leave {} unknown, as {why}", run.named()),
        })
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!("its organization {owner}'s settings {told}"))
}

/// That whether `repository`'s Actions settings let a workflow run `runs`
/// is unknown, as `why` says.
pub(crate) fn unknown(repository: &str, runs: &[Run<'_>], why: &str) -> Findings {
    Findings {
        notes: vec![format!(
            "Whether {repository}'s Actions settings let a workflow run {} is unknown: {why}.",
            names(runs)
        )],
        ..Findings::default()
    }
}

/// What `repository`'s Actions settings, read at GitHub's REST API at
/// `api` through `connect` with `token`, say of `runs` (ADR-0117).
pub(crate) async fn judged(
    connect: Connect<'_>,
    (api, repository): (&str, &str),
    token: Option<Secret<String>>,
    runs: &[Run<'_>],
) -> Findings {
    let unknown = |why: &str| unknown(repository, runs, why);
    let Some(token) = token else {
        return unknown(&format!(
            "{GITHUB_TOKEN} is not set; set it to a token that may read them, a classic token's {REPOSITORY_SCOPE} scope, and run herald doctor --online"
        ));
    };
    let Some((owner, name)) = repository
        .split_once('/')
        .filter(|(_, name)| !name.contains('/'))
    else {
        return unknown("GitHub names a repository as owner/name");
    };
    let http = match connect.reach(api) {
        Ok(http) => http,
        Err(why) => return unknown(&format!("{api} may not be reached: {why}")),
    };
    let reader = Reader {
        http: &http,
        api: api.trim_end_matches('/'),
        token: &token,
    };
    let whose = format!("repos/{}/{}", unreserved(owner), unreserved(name));
    let permissions = match reader
        .read::<Permissions>(&format!("{whose}/actions/permissions"), REPOSITORY_SCOPE)
        .await
    {
        Ok(permissions) => permissions,
        Err(why) => {
            let organization = owner_said(&reader, owner, runs).await;
            return unknown(&match organization {
                Some(organization) => format!(
                    "they could not be read, as {why}; {organization}, and the repository's own settings decide"
                ),
                None => format!("they could not be read, as {why}"),
            });
        }
    };
    if !permissions.enabled {
        return Findings {
            mistakes: vec![format!(
                "GitHub Actions is off for {repository}, so no workflow runs there; turn it on in the repository's Actions settings."
            )],
            ..Findings::default()
        };
    }
    let verdicts = reader
        .verdicts(
            (&whose, REPOSITORY_SCOPE, owner),
            permissions.allowed_actions.as_deref(),
            runs,
        )
        .await;
    let mut findings = said(repository, runs, verdicts);
    if permissions.sha_pinning_required {
        findings.notes.push(format!(
            "{repository}'s Actions settings require every action pinned by its full commit id, so a workflow names {} by its commit, as herald init writes it.",
            herald_action()
        ));
    }
    findings
}

/// The REST API of the GitHub that serves the web host `host`: GitHub's
/// own or a GHE.com tenant's, or a GitHub Enterprise Server's that a GitHub
/// source of `config` reads.
fn api_of(config: &Config, host: &str) -> Option<String> {
    if Forge::at(host) == Some(Forge::GitHub) {
        return Some(Forge::GitHub.api_at(host));
    }
    config.sources.values().find_map(|source| {
        let source = source.of::<ForgeSource>()?;
        let api = source.options.api.as_deref()?;
        (source.forge == Forge::GitHub
            && Address::parse(api).is_some_and(|address| address.host().eq_ignore_ascii_case(host)))
        .then(|| api.trim_end_matches('/').to_owned())
    })
}

/// What `herald doctor --online` finds of the Actions settings of the
/// repository whose `origin` holds the config at `path`, read through
/// `connect` with the token in `vars`' `GITHUB_TOKEN`, for herald's Action
/// at each ref the repository's workflows name it at, or at any ref where
/// they name none: nothing in a workflow's own run, which started under
/// them, nor where the origin is on no GitHub herald knows.
pub(crate) async fn doctored(
    config: &Config,
    path: &str,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
) -> Findings {
    if crate::output::on_actions(vars) {
        return Findings::default();
    }
    let directory = Path::new(path)
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let Some(remote) = crate::init::remote::of(directory) else {
        return Findings::default();
    };
    let Some(api) = api_of(config, remote.host()) else {
        return Findings::default();
    };
    let token = crate::var(vars, GITHUB_TOKEN).map(|token| Secret::named(GITHUB_TOKEN, token));
    let pins = crate::init::made::pinned(Ci::Actions, directory, herald_action()).await;
    let runs = if pins.is_empty() {
        vec![Run {
            action: herald_action(),
            reference: None,
        }]
    } else {
        pins.iter()
            .map(|pin| Run {
                action: herald_action(),
                reference: Some(pin),
            })
            .collect()
    };
    judged(connect, (&api, remote.path()), token, &runs).await
}

#[cfg(test)]
mod tests;
