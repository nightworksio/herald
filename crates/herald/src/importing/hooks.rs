//! `herald import webhooks`: the hooks of a repository, organization or
//! group, and a GitLab project's integrations, each read with a read token
//! through a closed list of fields, every other field dropped unread
//! (ADR-0097 decisions 1 to 3). A hook's URL is its credential: it is read
//! for its chat and host alone, and held in memory, known to the run's
//! scrubber, only where `--store-secrets` stores it.

use herald_core::itself::USER_AGENT;
use herald_core::{Address, Signal, unreserved};
use herald_ports::{Answered as _, Answering as _, Asking as _};
use herald_sources_forge::Forge;
use lunarlight_http::{Method, Request};
use lunarlight_redact::Learned;
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::mapped::{Chat, Feed, Imported, Place, Target, Told, Verdict, Wants};
use crate::Connect;

/// The most pages of hooks a listing reads.
const MOST_PAGES: u32 = 20;

/// How many hooks one page asks for.
const PAGE: u32 = 50;

/// The secret a Discord webhook's own payload paths end in, which herald's
/// destination posts without.
const DISCORD_SUFFIXES: [&str; 2] = ["/github", "/slack"];

/// What a hook's URL is held as for `--store-secrets`.
#[derive(Debug)]
pub(crate) enum Holding {
    /// A GitHub repository hook, whose configuration is read again with the
    /// narrowed token minted last.
    GithubHook(u64),
    /// The URL herald's destination posts to, read with the read token.
    Url(Secret<String>),
    /// Nothing can be stored, for this reason.
    Unstorable(String),
}

/// One place's URL held for `--store-secrets`.
#[derive(Debug)]
pub(crate) struct Held {
    /// The key of the place it posts to.
    pub(crate) key: String,
    /// Where it was read.
    pub(crate) origin: String,
    /// What is held.
    pub(crate) holding: Holding,
}

/// What the import reads: the forge, which hooks, and with what.
pub(crate) struct Reading<'a> {
    /// The forge.
    pub(crate) forge: Forge,
    /// The forge's API base.
    pub(crate) api: &'a str,
    /// The API base as the source writes it, where it is not the public
    /// instance's.
    pub(crate) written_api: Option<&'a str>,
    /// The repository, organization or group.
    pub(crate) scope: Scope<'a>,
    /// The read token.
    pub(crate) token: &'a Secret<String>,
    /// Whether URLs are held for `--store-secrets`.
    pub(crate) holding: bool,
}

/// Whose hooks are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope<'a> {
    /// One repository's or project's, by its path.
    Repository(&'a str),
    /// An organization's, or on GitLab a group's, by its path.
    Owner(&'a str),
}

/// A hook of a chat: the chat, its host, what herald's destination posts
/// to, or why that is not what the forge holds.
struct Classified {
    chat: Option<Chat>,
    host: String,
    posted: Result<String, String>,
}

/// The chat the hook at `url` posts to, read from its host.
fn classified(url: &str) -> Classified {
    let address = Address::parse(url);
    let host = address
        .as_ref()
        .map(|address| address.host().to_ascii_lowercase())
        .filter(|host| !host.is_empty())
        .unwrap_or_else(|| "no host".to_owned());
    let path = address.as_ref().map(Address::path).unwrap_or_default();
    let posted = url.split(['?', '#']).next().unwrap_or_default().to_owned();
    let (chat, posted) = match host.as_str() {
        "discord.com" | "discordapp.com" | "ptb.discord.com" | "canary.discord.com"
            if path.starts_with("/api/webhooks/") =>
        {
            let bare = DISCORD_SUFFIXES
                .iter()
                .find_map(|suffix| posted.strip_suffix(suffix))
                .map_or_else(|| posted.clone(), ToOwned::to_owned);
            (Some(Chat::Discord), Ok(bare))
        }
        "hooks.slack.com" => (Some(Chat::Slack), Ok(posted)),
        "hooks.slack-gov.com" => (Some(Chat::SlackGov), Ok(posted)),
        teams if teams.ends_with(".logic.azure.com") || teams.ends_with(".powerplatform.com") => {
            (Some(Chat::Teams), Ok(url.to_owned()))
        }
        office if office.ends_with(".webhook.office.com") => (
            Some(Chat::Teams),
            Err("it is an Office 365 connector's URL, and herald posts through a Workflows webhook; make one for the channel and store its URL".to_owned()),
        ),
        _ => (None, Err(String::new())),
    };
    Classified { chat, host, posted }
}

/// What herald's destination posts to for the hook at `url`, or why it
/// is not what the forge holds.
pub(crate) fn posted(url: &str) -> Result<String, String> {
    let classified = classified(url);
    match classified.chat {
        Some(_) => classified.posted,
        None => Err(format!("{} is no chat herald posts to", classified.host)),
    }
}

/// What one forge event, as a hook names it, maps to.
enum Maps {
    /// This signal.
    To(Signal),
    /// Runs, read from checks.
    Checks,
    /// Runs that ended so.
    Ended(&'static str),
    /// Tags: the event carries them among what has no equivalent.
    Tags(&'static str),
    /// Every event the forge sends.
    Every,
    /// Nothing herald announces, for this reason.
    No(&'static str),
}

/// Why pushes have no equivalent.
const PUSHES: &str = "herald announces no pushes";
/// Why comments have no equivalent.
const COMMENTS: &str = "herald announces no comments";
/// Why reviews have no equivalent.
const REVIEWS: &str = "herald announces no reviews";
/// Why members have no equivalent.
const MEMBERS: &str = "herald announces no members";
/// Why a push's or a creation's tag maps alone.
const TAG_PART: &str = "a tag is announced; a branch's push or creation has no equivalent";
/// What every event takes.
const EVERY: &str = "releases, tags, packages, runs, alerts, pull requests, issues, milestones and deployments are announced; pushes, comments, reviews and the rest have no equivalent";

/// What GitHub's webhook event `name` maps to; none where herald does not
/// know it.
fn github_event(name: &str) -> Option<Maps> {
    Some(match name {
        "release" => Maps::To(Signal::Release),
        "push" | "create" => Maps::Tags(TAG_PART),
        "pull_request" => Maps::To(Signal::PullRequest),
        "issues" => Maps::To(Signal::Issue),
        "workflow_run" => Maps::To(Signal::Run),
        "check_suite" | "check_run" | "status" => Maps::Checks,
        "code_scanning_alert"
        | "dependabot_alert"
        | "secret_scanning_alert"
        | "repository_vulnerability_alert" => Maps::To(Signal::Alert),
        "milestone" => Maps::To(Signal::Milestone),
        "registry_package" | "package" => Maps::To(Signal::Package),
        "*" => Maps::Every,
        "delete" => Maps::No("herald announces no deleted branch or tag"),
        "deployment" | "deployment_status" => Maps::To(Signal::Deployment),
        "pull_request_review" | "pull_request_review_comment" | "pull_request_review_thread" => {
            Maps::No(REVIEWS)
        }
        "issue_comment" | "commit_comment" | "discussion_comment" => Maps::No(COMMENTS),
        "discussion" => Maps::No("herald announces no discussions"),
        "gollum" => Maps::No("herald announces no wiki pages"),
        "fork" => Maps::No("herald announces no forks"),
        "watch" | "star" => Maps::No("herald announces no stars"),
        "member" | "membership" | "organization" | "team" | "team_add" => Maps::No(MEMBERS),
        "workflow_job" => Maps::No("herald announces a run, not its jobs"),
        _ => return None,
    })
}

/// What Forgejo's webhook event `name` maps to; none where herald does not
/// know it.
fn forgejo_event(name: &str) -> Option<Maps> {
    Some(match name {
        "release" => Maps::To(Signal::Release),
        "push" | "create" => Maps::Tags(TAG_PART),
        "issues" => Maps::To(Signal::Issue),
        "pull_request" => Maps::To(Signal::PullRequest),
        "package" => Maps::To(Signal::Package),
        "action_run_failure" | "workflow_run_failure" => Maps::Ended("failure"),
        "action_run_success" | "workflow_run_success" => Maps::Ended("success"),
        "workflow_run_cancelled" => Maps::Ended("cancelled"),
        "workflow_run_skipped" => Maps::Ended("skipped"),
        "delete" => Maps::No("herald announces no deleted branch or tag"),
        "fork" => Maps::No("herald announces no forks"),
        "issue_comment" | "pull_request_comment" | "pull_request_review_comment" => {
            Maps::No(COMMENTS)
        }
        "pull_request_review_approved" | "pull_request_review_rejected" => Maps::No(REVIEWS),
        "issue_assign"
        | "issue_label"
        | "issue_milestone"
        | "pull_request_assign"
        | "pull_request_label"
        | "pull_request_milestone"
        | "pull_request_sync"
        | "pull_request_review_request" => Maps::No(
            "herald announces what an issue or pull request did, not its assignees, labels, milestone, pushes or review requests",
        ),
        "wiki" => Maps::No("herald announces no wiki pages"),
        "repository" => Maps::No("herald announces no repository's creation or deletion"),
        "schedule" | "workflow_dispatch" => {
            Maps::No("herald announces a run once it ends, not what started it")
        }
        "workflow_run_running" | "workflow_run_waiting" | "workflow_run_blocked" => {
            Maps::No("herald announces a run once it ends")
        }
        job if job.starts_with("workflow_job_") => Maps::No("herald announces a run, not its jobs"),
        _ => return None,
    })
}

/// The flags of a GitLab hook or integration, by the field each is read
/// from, and what each maps to.
const GITLAB_FLAGS: [(&str, Maps); 19] = [
    ("releases_events", Maps::To(Signal::Release)),
    ("tag_push_events", Maps::To(Signal::Tag)),
    ("merge_requests_events", Maps::To(Signal::PullRequest)),
    ("issues_events", Maps::To(Signal::Issue)),
    ("confidential_issues_events", Maps::To(Signal::Issue)),
    ("pipeline_events", Maps::To(Signal::Run)),
    ("milestone_events", Maps::To(Signal::Milestone)),
    ("vulnerability_events", Maps::To(Signal::Alert)),
    ("push_events", Maps::No(PUSHES)),
    ("commit_events", Maps::No("herald announces no commits")),
    ("note_events", Maps::No(COMMENTS)),
    ("confidential_note_events", Maps::No(COMMENTS)),
    (
        "job_events",
        Maps::No("herald announces a pipeline, not its jobs"),
    ),
    (
        "wiki_page_events",
        Maps::No("herald announces no wiki pages"),
    ),
    ("deployment_events", Maps::To(Signal::Deployment)),
    (
        "feature_flag_events",
        Maps::No("herald announces no feature flags"),
    ),
    (
        "alert_events",
        Maps::No("herald announces security alerts, not GitLab's incident alerts"),
    ),
    (
        "emoji_events",
        Maps::No("herald announces no emoji reactions"),
    ),
    ("member_events", Maps::No(MEMBERS)),
];

/// A GitHub hook, as its listing is read.
#[derive(Deserialize)]
struct GithubHook {
    id: u64,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    events: Vec<String>,
    #[serde(default)]
    config: HookConfig,
}

/// A hook's configuration: its URL alone.
#[derive(Deserialize, Default)]
struct HookConfig {
    url: Option<String>,
}

/// A GitLab hook or integration, as its listing is read: each flag herald
/// maps or names, and nothing else.
#[derive(Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "GitLab answers each event a hook takes as a flag of its own"
)]
struct GitlabHook {
    id: Option<u64>,
    slug: Option<String>,
    #[serde(default = "active")]
    active: bool,
    url: Option<String>,
    #[serde(default)]
    url_variables: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    releases_events: bool,
    #[serde(default)]
    tag_push_events: bool,
    #[serde(default)]
    merge_requests_events: bool,
    #[serde(default)]
    issues_events: bool,
    #[serde(default)]
    confidential_issues_events: bool,
    #[serde(default)]
    pipeline_events: bool,
    #[serde(default)]
    milestone_events: bool,
    #[serde(default)]
    vulnerability_events: bool,
    #[serde(default)]
    push_events: bool,
    #[serde(default)]
    commit_events: bool,
    #[serde(default)]
    note_events: bool,
    #[serde(default)]
    confidential_note_events: bool,
    #[serde(default)]
    job_events: bool,
    #[serde(default)]
    wiki_page_events: bool,
    #[serde(default)]
    deployment_events: bool,
    #[serde(default)]
    feature_flag_events: bool,
    #[serde(default)]
    alert_events: bool,
    #[serde(default)]
    emoji_events: bool,
    #[serde(default)]
    member_events: bool,
}

impl GitlabHook {
    /// Each flag, by the field it is read from, in the order
    /// [`GITLAB_FLAGS`] names them.
    const fn flags(&self) -> [bool; 19] {
        [
            self.releases_events,
            self.tag_push_events,
            self.merge_requests_events,
            self.issues_events,
            self.confidential_issues_events,
            self.pipeline_events,
            self.milestone_events,
            self.vulnerability_events,
            self.push_events,
            self.commit_events,
            self.note_events,
            self.confidential_note_events,
            self.job_events,
            self.wiki_page_events,
            self.deployment_events,
            self.feature_flag_events,
            self.alert_events,
            self.emoji_events,
            self.member_events,
        ]
    }
}

/// A GitLab hook is active where it says nothing.
const fn active() -> bool {
    true
}

/// A Forgejo hook, as its listing is read.
#[derive(Deserialize)]
struct ForgejoHook {
    id: u64,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    events: Vec<String>,
    #[serde(default)]
    config: HookConfig,
    url: Option<String>,
    #[serde(default)]
    metadata: Option<MatrixMeta>,
}

/// A Forgejo Matrix hook's room and homeserver.
#[derive(Deserialize)]
struct MatrixMeta {
    homeserver_url: Option<String>,
    room_id: Option<String>,
}

/// The request for `url` with `token`, as `forge` takes it.
fn request(forge: Forge, url: String, token: &Secret<String>) -> Request {
    let request = Request::new(Method::Get, SecretText::plain(url));
    match forge {
        Forge::GitHub => herald_wire::github::headed(request).bearing(token.clone()),
        Forge::GitLab => request.identified(USER_AGENT).bearing(token.clone()),
        Forge::Forgejo => {
            herald_wire::forgejo::authorized(request.identified(USER_AGENT), token.clone())
        }
    }
}

/// What `forge`'s refusal of `what` with `status` says, naming what the
/// forge documents the token or its holder needs.
fn refused(forge: Forge, what: &str, status: u16) -> String {
    let needs = super::permits::reading(forge);
    format!("{what} were refused with {status}: {needs}")
}

/// Every item of the paged listing at `url` through `reading`, read as `T`.
///
/// # Errors
///
/// Where the forge cannot be reached, refuses, answers what is not the
/// listing, or lists more than [`MOST_PAGES`] pages.
async fn listed<T: DeserializeOwned>(
    connect: Connect<'_>,
    reading: &Reading<'_>,
    (url, what): (&str, &str),
) -> Result<Vec<T>, String> {
    paged(connect, reading, (url, what))
        .await?
        .into_iter()
        .map(|item| {
            serde_json::from_value(item)
                .map_err(|error| format!("{what} could not be read: {error}"))
        })
        .collect()
}

/// Every item of the paged listing at `url` through `reading`.
///
/// # Errors
///
/// As [`listed`].
async fn paged(
    connect: Connect<'_>,
    reading: &Reading<'_>,
    (url, what): (&str, &str),
) -> Result<Vec<serde_json::Value>, String> {
    let http = connect.reach(reading.api)?;
    let joiner = if url.contains('?') { '&' } else { '?' };
    let size = match reading.forge {
        Forge::Forgejo => "limit",
        Forge::GitHub | Forge::GitLab => "per_page",
    };
    let mut all = Vec::new();
    for page in 1..=MOST_PAGES {
        let paged = format!("{url}{joiner}{size}={PAGE}&page={page}");
        let answer = http
            .answer(request(reading.forge, paged, reading.token))
            .await
            .map_err(|error| format!("{what} could not be read: {error}"))?;
        if !answer.succeeded() {
            return Err(refused(reading.forge, what, answer.status));
        }
        let items: Vec<serde_json::Value> =
            herald_wire::read(super::ANSWER, herald_wire::PARSE_LIMIT, answer.whole())
                .map_err(|error| format!("{what} could not be read: {error}"))?;
        let ended = items.len() < PAGE as usize;
        all.extend(items);
        if ended {
            return Ok(all);
        }
    }
    Err(format!(
        "{what} list more than {}; import a narrower scope",
        MOST_PAGES * PAGE
    ))
}

/// The hooks `reading` names, read through `connect`, each told, and each
/// URL held for `--store-secrets` where `reading` holds them, made known to
/// `scrubber`.
///
/// # Errors
///
/// Where a listing cannot be read.
pub(crate) async fn read(
    connect: Connect<'_>,
    reading: &Reading<'_>,
    scrubber: &Learned,
) -> Result<(Imported, Vec<Held>), String> {
    let mut found = Found {
        imported: Imported::default(),
        held: Vec::new(),
        target: target(reading),
        holding: reading.holding,
        scrubber,
    };
    let (api, scope) = (reading.api, reading.scope);
    match (reading.forge, scope) {
        (Forge::GitHub, _) => {
            let url = match scope {
                Scope::Repository(path) => format!("{api}/repos/{path}/hooks"),
                Scope::Owner(org) => format!("{api}/orgs/{}/hooks", unreserved(org)),
            };
            for hook in listed::<GithubHook>(connect, reading, (&url, "the hooks")).await? {
                found.github(&hook, scope);
            }
        }
        (Forge::GitLab, Scope::Repository(path)) => {
            let base = format!("{api}/projects/{}", unreserved(path));
            for hook in
                listed::<GitlabHook>(connect, reading, (&format!("{base}/hooks"), "the hooks"))
                    .await?
            {
                found.gitlab(&hook, path);
            }
            for integration in listed::<GitlabHook>(
                connect,
                reading,
                (&format!("{base}/integrations"), "the integrations"),
            )
            .await?
            {
                found.gitlab(&integration, path);
            }
        }
        (Forge::GitLab, Scope::Owner(group)) => {
            let url = format!("{api}/groups/{}/hooks", unreserved(group));
            for hook in listed::<GitlabHook>(connect, reading, (&url, "the hooks")).await? {
                found.gitlab(&hook, group);
            }
        }
        (Forge::Forgejo, _) => {
            let url = match scope {
                Scope::Repository(path) => format!("{api}/repos/{path}/hooks"),
                Scope::Owner(org) => format!("{api}/orgs/{}/hooks", unreserved(org)),
            };
            for hook in listed::<ForgejoHook>(connect, reading, (&url, "the hooks")).await? {
                found.forgejo(&hook, scope);
            }
        }
    }
    Ok((found.imported, found.held))
}

/// The source's target of `reading`.
fn target(reading: &Reading<'_>) -> Target {
    let (repository, owner) = match reading.scope {
        Scope::Repository(path) => (Some(path.to_owned()), None),
        Scope::Owner(owner) => (None, Some(owner.to_owned())),
    };
    Target {
        forge: reading.forge.kind(),
        repository,
        owner,
        api: reading.written_api.map(ToOwned::to_owned),
    }
}

/// What is found so far.
struct Found<'s> {
    imported: Imported,
    held: Vec<Held>,
    target: Target,
    holding: bool,
    scrubber: &'s Learned,
}

impl Found<'_> {
    /// `hook` of GitHub's `scope`.
    fn github(&mut self, hook: &GithubHook, scope: Scope<'_>) {
        let origin = format!("hook {} of {}", hook.id, named(scope));
        let Some(place) = self.place(&origin, hook.active, hook.config.url.as_deref(), &|_| None)
        else {
            return;
        };
        let wants = self.events(&origin, &hook.events, github_event);
        if self.holding && wants.is_some() {
            let holding = match scope {
                Scope::Repository(_) => Holding::GithubHook(hook.id),
                Scope::Owner(_) => Holding::Unstorable(
                    "an organization's hook is stored into no repository's secrets".to_owned(),
                ),
            };
            self.hold(&place.0, &origin, holding);
        }
        self.feed(origin, place.0, wants);
    }

    /// `hook`, a GitLab hook or integration of `path`.
    fn gitlab(&mut self, hook: &GitlabHook, path: &str) {
        let integration = hook.slug.clone();
        let origin = match (&integration, hook.id) {
            (Some(slug), _) => format!("integration {slug} of {path}"),
            (None, id) => format!("hook {} of {path}", id.unwrap_or_default()),
        };
        let integrated = |slug: &str| match slug {
            "discord" => Some(Chat::Discord),
            "slack" => Some(Chat::Slack),
            "microsoft-teams" => Some(Chat::Teams),
            _ => None,
        };
        let place = if let Some(slug) = &integration {
            let Some(chat) = integrated(slug) else {
                self.imported.tell(Told::of(
                    &origin,
                    slug,
                    Verdict::Unmapped("it posts to no chat herald posts to".to_owned()),
                ));
                return;
            };
            if !hook.active {
                self.imported.tell(Told::of(
                    &origin,
                    slug,
                    Verdict::Unmapped("it is not active".to_owned()),
                ));
                return;
            }
            let place = Place {
                chat,
                bot: None,
                secret: None,
                key: origin.clone(),
            };
            Some((place, Err("GitLab's documentation does not say an integration's settings are read back with its webhook".to_owned())))
        } else {
            self.place(&origin, hook.active, hook.url.as_deref(), &|host| {
                (!hook.url_variables.is_empty()).then(|| {
                    format!("its URL holds masked variables, so the one GitLab shows for {host} is not what it posts to")
                })
            })
        };
        let Some((place, posted)) = place else {
            return;
        };
        let mut wants = Wants::default();
        let mut mapped = false;
        for ((field, maps), set) in GITLAB_FLAGS.iter().zip(hook.flags()) {
            if !set {
                continue;
            }
            let what = field.trim_end_matches("_events").replace('_', " ");
            if *field == "confidential_issues_events" {
                wants.confidential = true;
            }
            mapped |= self.mapped(&origin, &what, maps, &mut wants);
        }
        let wants = mapped.then_some(wants);
        if self.holding && wants.is_some() {
            let holding = match posted {
                Ok(url) => Holding::Url(self.secret(url)),
                Err(why) => Holding::Unstorable(why),
            };
            self.hold(&place, &origin, holding);
        }
        self.feed(origin, place, wants);
    }

    /// `hook` of Forgejo's `scope`.
    fn forgejo(&mut self, hook: &ForgejoHook, scope: Scope<'_>) {
        let origin = format!("hook {} of {}", hook.id, named(scope));
        let url = hook.url.as_deref().or(hook.config.url.as_deref());
        let place = match hook.kind.as_str() {
            "matrix" => {
                let meta = hook.metadata.as_ref();
                let homeserver = meta.and_then(|meta| meta.homeserver_url.clone());
                let room = meta.and_then(|meta| meta.room_id.clone());
                match (hook.active, homeserver, room) {
                    (false, _, _) => {
                        self.imported.tell(Told::of(&origin, "matrix", Verdict::Unmapped("it is not active".to_owned())));
                        None
                    }
                    (true, Some(homeserver), Some(room)) => Some((
                        Place {
                            chat: Chat::Matrix(homeserver),
                            bot: Some(room),
                            secret: None,
                            key: origin.clone(),
                        },
                        Err("a Matrix bot's access token is not read; Forgejo sends it in a header herald drops unread".to_owned()),
                    )),
                    (true, _, _) => {
                        self.imported.tell(Told::of(&origin, "matrix", Verdict::Unread));
                        None
                    }
                }
            }
            "slack" | "discord" | "msteams" => self.place(&origin, hook.active, url, &|_| None),
            other => {
                self.imported.tell(Told::of(
                    &origin,
                    other,
                    Verdict::Unmapped("it posts to no chat herald posts to".to_owned()),
                ));
                None
            }
        };
        let Some((place, posted)) = place else {
            return;
        };
        let wants = self.events(&origin, &hook.events, forgejo_event);
        if self.holding && wants.is_some() {
            let holding = match (scope, posted) {
                (Scope::Owner(_), _) => Holding::Unstorable(
                    "an organization's hook is stored into no repository's secrets".to_owned(),
                ),
                (Scope::Repository(_), Ok(url)) => Holding::Url(self.secret(url)),
                (Scope::Repository(_), Err(why)) => Holding::Unstorable(why),
            };
            self.hold(&place, &origin, holding);
        }
        self.feed(origin, place, wants);
    }

    /// The place a hook at `url` posts to, with what herald's destination
    /// posts to or why not, where it is an active hook of a chat herald
    /// posts to; else told why not.
    fn place(
        &mut self,
        origin: &str,
        active: bool,
        url: Option<&str>,
        masked: &dyn Fn(&str) -> Option<String>,
    ) -> Option<(Place, Result<String, String>)> {
        let classified = classified(url.unwrap_or_default());
        let Some(chat) = classified.chat else {
            self.imported.tell(Told::of(
                origin,
                &classified.host,
                Verdict::Unmapped("it posts to no chat herald posts to".to_owned()),
            ));
            return None;
        };
        if !active {
            self.imported.tell(Told::of(
                origin,
                &classified.host,
                Verdict::Unmapped("it is not active".to_owned()),
            ));
            return None;
        }
        let posted = match masked(&classified.host) {
            Some(why) => Err(why),
            None => classified.posted,
        };
        let place = Place {
            chat,
            bot: None,
            secret: None,
            key: origin.to_owned(),
        };
        Some((place, posted))
    }

    /// What `events` take, each told as `of` maps it; none where nothing
    /// maps.
    fn events(
        &mut self,
        origin: &str,
        events: &[String],
        of: fn(&str) -> Option<Maps>,
    ) -> Option<Wants> {
        let mut wants = Wants::default();
        let mut mapped = false;
        for event in events {
            match of(event) {
                Some(maps) => mapped |= self.mapped(origin, event, &maps, &mut wants),
                None => self.imported.tell(Told::of(origin, event, Verdict::Unread)),
            }
        }
        mapped.then_some(wants)
    }

    /// `what`, mapping as `maps` says, written into `wants` and told;
    /// whether it maps.
    fn mapped(&mut self, origin: &str, what: &str, maps: &Maps, wants: &mut Wants) -> bool {
        let verdict = match maps {
            Maps::To(signal) => {
                wants.signals.insert(*signal);
                if *signal == Signal::Run {
                    read_from(wants, "actions");
                }
                Verdict::Mapped
            }
            Maps::Checks => {
                wants.signals.insert(Signal::Run);
                read_from(wants, "checks");
                Verdict::Mapped
            }
            Maps::Ended(conclusion) => {
                wants.signals.insert(Signal::Run);
                wants.runs.conclusions.push((*conclusion).to_owned());
                Verdict::Mapped
            }
            Maps::Tags(why) => {
                wants.signals.insert(Signal::Tag);
                Verdict::Partly((*why).to_owned())
            }
            Maps::Every => {
                wants.signals.extend(Signal::ALL);
                Verdict::Partly(EVERY.to_owned())
            }
            Maps::No(why) => Verdict::Unmapped((*why).to_owned()),
        };
        let maps = !matches!(verdict, Verdict::Unmapped(_));
        self.imported.tell(Told::of(origin, what, verdict));
        maps
    }

    /// `url` as a secret the run's scrubber knows.
    fn secret(&self, url: String) -> Secret<String> {
        let secret = Secret::named("webhook", url);
        self.scrubber.keep(&secret);
        secret
    }

    /// `holding` held for the place `place` from `origin`.
    fn hold(&mut self, place: &Place, origin: &str, holding: Holding) {
        self.held.push(Held {
            key: place.key.clone(),
            origin: origin.to_owned(),
            holding,
        });
    }

    /// The feed of `place` from `origin`, where `wants` takes anything.
    fn feed(&mut self, origin: String, place: Place, wants: Option<Wants>) {
        if let Some(mut wants) = wants {
            if wants.runs.from == ["actions"] {
                wants.runs.from.clear();
            }
            self.imported.feeds.push(Feed {
                origin,
                target: self.target.clone(),
                place,
                wants,
            });
        }
    }
}

/// `from` among where `wants` reads runs from, once, in order of name.
fn read_from(wants: &mut Wants, from: &str) {
    if !wants.runs.from.iter().any(|held| held == from) {
        wants.runs.from.push(from.to_owned());
        wants.runs.from.sort();
    }
}

/// `scope` named in a hook's origin.
fn named(scope: Scope<'_>) -> String {
    match scope {
        Scope::Repository(path) => path.to_owned(),
        Scope::Owner(owner) => format!("the owner {owner}"),
    }
}

#[cfg(test)]
mod tests;
