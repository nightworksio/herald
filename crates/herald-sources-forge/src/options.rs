use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use herald_core::merging::Update;
use herald_core::{
    CodeownersRef, Duration, Glob, Missing, Prefer, PrereleaseRule, SecretRef, Signal, Size,
    Visibility, Zoning, api_url, path_of_names,
};
use herald_wire::{PARSE_LIMIT, Reading};

use crate::Forge;

pub(crate) use alerts::AlertChoice;
pub use alerts::{ALERT_ACTIONS, AlertAction, Alerts, Severity, Tool};
pub use approving::{
    APPROVE_BOT_GITLAB, APPROVE_BOT_SHARED, APPROVE_BOT_UNREAD, APPROVE_BOTH,
    APPROVE_SIGN_IN_READS, APPROVE_SIGN_IN_UNREAD, APPROVE_TOKEN_GITLAB, APPROVE_TOKEN_UNREAD,
    APPROVE_UNSIGNED, APPROVE_UNSIGNED_GITLAB, AS_HERALD_GITLAB, ApproveBot, ApproveSignIn,
    ApproveToken, Approving, GITLAB_APPROVE_SCOPE, HandingOver, UNAPPROVING, WARN_NONE,
    WARN_UNREAD,
};
pub use codeowners::{MOST_CODEOWNERS_PATH, MOST_CODEOWNERS_PATHS};
pub(crate) use deployments::DeploymentChoice;
pub use deployments::{
    DEPLOYMENT_STATES, DeploymentAnnounce, DeploymentState, Deployments, FORGEJO_UNDEPLOYED,
};
pub use discovery::Discovery;
pub use hooks::MemberHooks;
pub(crate) use issues::IssueChoice;
pub use issues::{ISSUE_ACTIONS, IssueAction, Issues};
pub use merging::{FORGEJO_QUEUELESS, FORGEJO_RETRIES, GITHUB_FAST_FORWARD, GITLAB_UPDATES};
pub(crate) use milestones::MilestoneChoice;
pub use milestones::{
    MILESTONE_ACTIONS, MOST_MILESTONES, MOST_MILESTONES_ALLOWED, MilestoneAction, Milestones,
};
pub use owner::{
    KEEP_MEMBERS, KEY, MOST_LISTED, MOST_MEMBERS, MOST_MEMBERS_ALLOWED, Members, Values,
};
pub(crate) use packages::{
    CONTAINER, GITHUB_PACKAGE_TYPES, MOST_PACKAGES, MOST_PACKAGES_ALLOWED, image_name,
    registry_host,
};
pub use packages::{PackageVisibility, PackagesThrough};
pub(crate) use pulls::PullChoice;
pub use pulls::{PULL_ACTIONS, PullAction, Pulls};
pub(crate) use runs::RunChoice;
pub use runs::{
    ChosenWorkflows, Conclusion, RUN_ACTIONS, RUN_FROM, RunAction, RunFrom, Runs, Workflows,
};
pub use signals::{EDITS_DEPTH, Signals, TAG_WINDOW};
pub use teams::TeamsFrom;
pub use transport::{FEED_PAGE, FEED_PAGES, GRAPHQL_BATCH, GRAPHQL_BATCH_ALLOWED, Transport};
pub use write::{
    FORGEJO_UNWRITTEN, GITHUB_APPS, GITHUB_SCOPES, GITLAB_SCOPES, SignIn, Write, read_only, unread,
};
pub(crate) use write::{client_id, web_of};

/// What an owner source makes of the repositories one glob names.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Override {
    /// The project their events are announced as, a template as the
    /// source's `project` is; the source's where absent.
    pub project: Option<String>,
    /// What they announce, as the source's `signals` writes it; the
    /// source's where absent.
    pub signals: Option<Vec<Signal>>,
    /// How a pre-release of theirs is told, as the source's `prerelease`
    /// writes it; the source's where absent.
    pub prerelease: Option<PrereleaseRule>,
    /// The routes their events also reach, by id, whatever sources those
    /// routes name; each route's other keys still narrow what it takes.
    pub routes: Option<Vec<String>>,
    /// Whether `routes` are the only routes their events reach, leaving out
    /// the routes that name the source; false where absent.
    pub routes_only: Option<bool>,
    /// Their areas, as the source's `areas` writes them, in place of the
    /// source's; the source's where absent (ADR-0071, ADR-0073).
    #[schemars(with = "Option<codeowners::Zones>")]
    pub areas: Option<Zoning>,
    /// Where their CODEOWNERS file is looked for, as the source's
    /// `codeowners` writes it; the source's where absent (ADR-0073).
    pub codeowners: Option<Vec<String>>,
    /// The branch their CODEOWNERS file is read at, as the source's
    /// `codeowners_ref` writes it; the source's where absent (ADR-0073).
    pub codeowners_ref: Option<CodeownersRef>,
}

/// A forge source's options in `herald.toml` (ADR-0006, ADR-0029, ADR-0030).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceOptions {
    /// The repository, as `owner/name`, or a GitLab project's full path,
    /// such as `group/subgroup/name`; or `owner` in its place.
    #[schemars(example = "nightworksio/herald")]
    pub repository: Option<String>,
    /// The organization, GitLab group or user whose repositories are the
    /// source's members, each polled on its own, in place of `repository`.
    #[schemars(example = SourceOptions::OWNER)]
    pub owner: Option<String>,
    /// The API's base URL, for a forge that is not GitHub, GitLab.com or
    /// Codeberg: a GitHub Enterprise Server's `https://ghe.example/api/v3`,
    /// a GHE.com tenant's `https://api.acme.ghe.com`, a self-managed or
    /// Dedicated GitLab's `https://gitlab.example/api/v4`, or a Forgejo's
    /// `https://forge.example/api/v1`. Where absent, it is the CI run's own
    /// when announcing the run's repository, and otherwise the forge's
    /// public instance. An owner is listed at the same base.
    pub api: Option<String>,
    /// A token that reaches a private repository or raises the API's rate
    /// limit, such as the run's `GITHUB_TOKEN`.
    pub token: Option<SecretRef>,
    /// The GitHub App the source reads as, by the name of its
    /// `[github_apps.<name>]` table, in place of `token`: herald mints an
    /// installation token for each round.
    pub app: Option<String>,
    /// The id of the App's installation tokens are minted for; looked up
    /// on the owner, or on the repository, where absent.
    #[schemars(with = "Option<std::num::NonZeroU64>")]
    pub installation: Option<std::num::NonZeroU64>,
    /// How many of the newest events the first poll announces, and the
    /// first poll of each signal but `package` the source takes later
    /// (ADR-0127); none where absent (ADR-0003). For an owner, it applies
    /// to the members the first listing finds; a member found later
    /// announces only what it publishes after it was found.
    #[serde(default)]
    pub backfill: usize,
    /// What a poll makes of its repository answered as not found (404): a
    /// failed poll ("fail"), counted towards `[run] failing_polls`; or
    /// nothing yet ("wait"), read again at the next poll and never a failed
    /// poll, which `herald doctor --online` names. A 404 for anything else,
    /// such as a release or a tag, fails the poll either way, and an owner
    /// source takes none. "fail" where absent (ADR-0129).
    pub missing: Option<Missing>,
    /// The secret the forge signs its webhook deliveries to `herald server`
    /// with: GitHub's and Forgejo's webhook secret, or GitLab's signing
    /// token (ADR-0007). An owner source takes its repositories' and its
    /// organization's deliveries, and announces one only where the owner's
    /// last membership record holds the repository when its work runs.
    pub webhook: Option<SecretRef>,
    /// How many of the newest items one page of each listing a poll reads
    /// asks for: releases, tags, runs, pull requests, issues, alerts and
    /// package versions; 30 where absent.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub page: Option<NonZeroUsize>,
    /// The most pages of each listing one poll reads, a page after the
    /// first read only where the one before holds nothing the poll before
    /// had read; 4 where absent, and at most 16. A first poll, and the
    /// first poll of a signal taken later, read one. A poll that stops
    /// there before it reaches what the poll before had read says so, and
    /// `herald status` and `herald doctor` name the source (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub pages: Option<NonZeroUsize>,
    /// How many identities the cursor remembers, newest first: where
    /// absent, 500, or every identity one poll may list of tags, image tags,
    /// runs, check suites, statuses, deployments, milestones and GitLab's
    /// releases, which a listing tells by their identity alone, where that
    /// is more; and at least `page` and that many. A store whose records
    /// are too small lowers `pages`, then `most_packages` or `most_tags`,
    /// then `page`, where the source names none (ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub remembered: Option<NonZeroUsize>,
    /// The most of an answer parsed; "4MiB" where absent, and at most four
    /// times that.
    pub parse: Option<Size>,
    /// The names of the owner's repositories taken, as globs in which `*`
    /// stands for any run of characters, `?` for any one and `[...]` for
    /// any one of a class, ignoring case; every name where absent.
    #[serde(default)]
    #[schemars(example = SourceOptions::INCLUDE)]
    pub include: Vec<String>,
    /// The names left out, as `include` writes them, whatever `include`
    /// says.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Topics, any one of which a member holds; any where absent.
    #[serde(default)]
    pub topics: Vec<String>,
    /// The visibilities taken; only public repositories where absent. A
    /// repository whose visibility the forge does not name is private. A
    /// route that takes a private or internal member is refused unless it
    /// is `private` (`[doctor] private_to_public`).
    pub visibility: Option<Vec<Visibility>>,
    /// Whether archived repositories are taken.
    #[serde(default)]
    pub archived: bool,
    /// Whether forks are taken.
    #[serde(default)]
    pub fork: bool,
    /// Whether template repositories are taken.
    #[serde(default)]
    pub template: bool,
    /// Languages, any one of which a member is written in; any where
    /// absent.
    #[serde(default)]
    pub language: Vec<String>,
    /// Custom properties, every one of which a member holds with one of the
    /// values given, such as `{ team = "media", tier = ["core", "edge"] }`.
    #[serde(default)]
    pub properties: BTreeMap<String, Values>,
    /// Whether a GitLab group's members include the projects of its
    /// subgroups; true where absent.
    pub subgroups: Option<bool>,
    /// The most repositories a listing reads before the filters; 10000
    /// where absent. A listing over it refuses the source for the round.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_listed: Option<NonZeroUsize>,
    /// The most members the filters may keep; 1000 where absent, and at
    /// most 100000. A selection over it refuses the source for the round.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_members: Option<NonZeroUsize>,
    /// How long a member that left the selection keeps its cursor before it
    /// is forgotten; "30d" where absent.
    pub keep_members: Option<Duration>,
    /// How many repositories one page of the listing asks for; 100 where
    /// absent on GitHub and GitLab, and 50 on Forgejo, whose instances
    /// answer at most 50 unless configured otherwise.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub listed_page: Option<NonZeroUsize>,
    /// The member file: where given, the names it lists are the source's
    /// members, which the filters narrow, read as TOML or JSON by its
    /// extension.
    pub members: Option<Members>,
    /// The arrays of the member file that list repositories, such as
    /// `["repo", "ungoverned"]`; the file's own array where absent, which
    /// only JSON can hold.
    #[serde(default)]
    pub tables: Vec<String>,
    /// The field each entry of the member file names its repository by;
    /// "name" where absent.
    pub key: Option<String>,
    /// The project a member's events are announced as, a template of
    /// `repository.name`, `repository.path`, `repository.owner`,
    /// `repository.id`, `repository.topics`, `repository.properties` and
    /// `repository.visibility`; the repository's name where absent.
    #[schemars(example = SourceOptions::PROJECT)]
    pub project: Option<String>,
    /// What the source makes of the repositories each glob names, as
    /// `include` writes them; where several name one repository, the
    /// narrowest that sets a key gives it.
    #[serde(default)]
    pub repositories: BTreeMap<String, Override>,
    /// The areas of its repositories, each a name and the path globs, as
    /// `include` writes them, any of which a changed path falls in it by,
    /// such as `{ web = ["web/**", "packages/ui/**"] }`: at most
    /// `most_areas` areas and 1000 globs, each name and glob at most 128 and 256 characters,
    /// a path over 1024 falling in none. A view reading the source reads
    /// the paths each pull request's head changes, as one predicting
    /// conflicts does, and each row names its areas; none where absent
    /// (ADR-0071). Or "codeowners": each owner the repository's CODEOWNERS
    /// file names for a changed path, a team, a group, a role or a login,
    /// never an email, and each GitLab section, is an area (ADR-0073).
    #[schemars(with = "Option<codeowners::Zones>")]
    pub areas: Option<Zoning>,
    /// Where a repository's CODEOWNERS file is looked for, in order, the
    /// first found read: at most 8 paths in the repository; where absent,
    /// the forge's own places in its own order: GitHub `.github/`, the
    /// root, `docs/`; GitLab the root, `docs/`, `.gitlab/`; Forgejo the
    /// root, `docs/`, `.gitea/`, `.forgejo/` (ADR-0073).
    pub codeowners: Option<Vec<String>>,
    /// The branch a repository's CODEOWNERS file is read at: "base", the
    /// branch each pull request merges into, or "default", the
    /// repository's default branch; where absent, the one the forge
    /// applies: "base" on GitHub and GitLab, "default" on Forgejo (Gitea
    /// applies "base": set it there) (ADR-0073).
    pub codeowners_ref: Option<CodeownersRef>,
    /// The most of a CODEOWNERS file downloaded and read, a longer file
    /// refused unread; "128KiB" where absent, and at most "3MiB", GitHub's
    /// own limit (ADR-0073, ADR-0074).
    pub most_codeowners: Option<Size>,
    /// The most areas the source reads a repository's table or
    /// CODEOWNERS file naming: a table naming more is refused as the
    /// config is read, a file naming more is refused whole as it is read,
    /// and doctor says so; 200 where absent, and at most 2000, since each
    /// area is a group of a board and is matched against every changed
    /// path (ADR-0074).
    pub most_areas: Option<usize>,
    /// Where the teams a view's load counts come from: the config's
    /// `[teams.<name>]` alone ("config"), or also the forge's own teams of
    /// the organization or group owning the source's repositories
    /// ("forge"), a team the config names keeping the config's members.
    /// Each round a view showing its load reads the source, it reads at
    /// most 100 teams, each with at most 500 members, by one request a
    /// page; the members' logins are held for the round alone, never shown
    /// or kept, and a forge team's name and figures reach only a route that
    /// says `private = true` and `herald queue` with `--private` or
    /// `[cli] private`. GitHub's teams are each `org/team`, needing
    /// Members: read as a GitHub App or fine-grained token, or `read:org` as
    /// a classic token, on GitHub Enterprise Server and GHE.com too;
    /// GitLab's are the group and each group under it, by full path,
    /// needing `read_api`, self-managed included; Forgejo's and Gitea's are
    /// each `org/team`, needing `read:organization`. A forge that refuses folds
    /// the load as "config" does, and `herald doctor --online` names the
    /// permission; "config" where absent (ADR-0077).
    pub teams: Option<TeamsFrom>,
    /// How an owner source finds the repositories that join or leave it:
    /// listing the owner each round ("list"), or only where it holds no
    /// listing, its selection changed or a delivery said the owner's
    /// repositories changed ("push"); "list" where absent.
    pub discovery: Option<Discovery>,
    /// Who registers a project webhook on each member of a GitLab owner,
    /// whose group cannot send its own on GitLab Free: no one ("off"),
    /// `herald hooks <name>` ("setup"), or each poll round too ("round");
    /// "off" where absent. Each hook points at `[server] url` and is signed
    /// with `webhook`.
    pub member_hooks: Option<MemberHooks>,
    /// How an owner's members are polled; "auto" where absent. GitHub
    /// offers auto, graphql, rest and events; GitLab auto, graphql and rest;
    /// Forgejo auto, rest and feed.
    pub transport: Option<Transport>,
    /// The GraphQL endpoint of a GitHub or GitLab owner source; beside
    /// `api` where absent: `/api/graphql` on a GitHub Enterprise Server
    /// whose `api` ends in `/api/v3` and on GitLab, whose `api` ends in
    /// `/api/v4`, and `/graphql` on GitHub and GHE.com.
    pub graphql: Option<String>,
    /// How many members one GraphQL request asks for; 50 where absent, and
    /// at most 100.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub graphql_batch: Option<NonZeroUsize>,
    /// How many activities one page of a Forgejo owner's feed asks for
    /// under `transport = "feed"`; 50 where absent, and at most 200.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub feed_page: Option<NonZeroUsize>,
    /// How many pages of a Forgejo owner's feed a round reads back before
    /// it polls every member; 3 where absent, and at most 12.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub feed_pages: Option<NonZeroUsize>,
    /// What the source announces of each repository: its published Releases,
    /// its version tags, the versions of its packages, or several;
    /// `["release"]` where absent. A tag and a Release of it share one
    /// identity, so each route announces it once.
    #[schemars(example = SourceOptions::SIGNALS)]
    pub signals: Option<Vec<Signal>>,
    /// How a pre-release is told: by the forge's flag or a pre-release part
    /// in the version ("either"), by the flag alone ("flag"), or by the
    /// version alone ("tag"); "either" where absent. A tag carries no flag,
    /// and neither does a GitLab release.
    pub prerelease: Option<PrereleaseRule>,
    /// Which of a tag and its Release is announced where a repository's
    /// signals take both: the Release, a tag with none waiting for it as
    /// long as `tag_window` ("release"), or whichever comes first
    /// ("first"); "release" where absent. Holding a tag needs a store that
    /// keeps held events, which the markers store does not.
    pub prefer: Option<Prefer>,
    /// How long a tag with no Release waits for one, counted from when
    /// herald first sees the tag; "1h" where absent, and at most "7d".
    pub tag_window: Option<Duration>,
    /// How many of the newest Releases a poll watches for an edit of their
    /// name or notes, where a route taking the source edits them
    /// (`edits = "release"`); 30 where absent, and at most `page`.
    pub edits_depth: Option<usize>,
    /// The types of package announced where the signals take "package", as
    /// the forge names them, such as `["container", "npm"]`; every type
    /// where absent. GitHub's are npm, maven, rubygems, docker, nuget and
    /// container.
    pub package_types: Option<Vec<String>>,
    /// The packages announced, as globs as `include` writes them; every
    /// package where absent. Beside `packages_through = "registry"`, each
    /// image's whole name.
    #[serde(default)]
    pub packages: Vec<String>,
    /// The container tags that move from one image to the next, which are
    /// never announced, as globs as `include` writes them; `["latest",
    /// "sha256-*"]` where absent, as a `sha256-<digest>` tag holds a
    /// signature or attestation and names no version.
    pub moving: Option<Vec<String>>,
    /// The host of the container registry an image is named on, as in
    /// `registry.example:5000`: where absent, ghcr.io beside GitHub's API,
    /// `containers.<host>` beside a GitHub Enterprise Server's or a GHE.com
    /// tenant's, each image's own on GitLab, and the instance's on Forgejo.
    pub registry: Option<String>,
    /// The most entries one listing of packages reads; 1000 where absent,
    /// and at most 100000. A listing over it refuses the source for the
    /// round.
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_packages: Option<NonZeroUsize>,
    /// Who may see a package's version: the stricter of the package's own
    /// visibility and its repository's ("stricter"), or the package's own
    /// ("package"); "stricter" where absent. A version not everyone may see
    /// reaches only `private` routes under `[doctor] private_to_public =
    /// "refuse"`.
    pub package_visibility: Option<PackageVisibility>,
    /// Where the package signal reads versions: "api", the forge's
    /// packages API, where absent; or "registry", each image `packages`
    /// names, the repository's owner's on `registry`, read through the OCI
    /// Distribution API: on ghcr.io with the source's token, sent to
    /// ghcr.io's token service alone, where it has one, and with an
    /// anonymous pull token otherwise, so a public image needs no token.
    /// "registry" is GitHub's, on a source naming one repository.
    pub packages_through: Option<PackagesThrough>,
    /// The most tags the registry's listing of an image `packages` names
    /// reads, where `packages_through = "registry"`; at most 100000. An
    /// image listing more is refused for the round. The cursor remembers
    /// every tag, so where absent it is 10000, or as many as the store
    /// keeps in one record where that is fewer, which the doctor names; a
    /// value the store's records cannot hold is refused (ADR-0042,
    /// ADR-0128).
    #[schemars(with = "Option<NonZeroUsize>")]
    pub most_tags: Option<NonZeroUsize>,
    /// Which runs are announced where the signals take "run": what they
    /// are read from, what they did, how they ended, and their branches,
    /// triggers and workflows; every finished run of the forge's own CI
    /// where absent.
    pub runs: Option<Runs>,
    /// Which security alerts are announced where the signals take
    /// "alert": what raised them, what they did and how severe they are;
    /// every tool's raised and reopened alerts where absent.
    pub alerts: Option<Alerts>,
    /// Which pull requests are announced where the signals take
    /// "pull-request": what they did, whether drafts are, and their labels
    /// and authors; every pull request opened, ready for review or merged
    /// where absent.
    pub pulls: Option<Pulls>,
    /// Which issues are announced where the signals take "issue": what
    /// they did, and their labels and authors; every issue opened, closed
    /// or reopened where absent.
    pub issues: Option<Issues>,
    /// Which milestones are announced where the signals take "milestone":
    /// what they did, their titles, and whether their counts and a GitLab
    /// group's milestones are read; every milestone closed where absent.
    pub milestones: Option<Milestones>,
    /// Which deployments are announced where the signals take
    /// "deployment": their environments and states, whether they went to
    /// production, and whether each state ends in a post of its own or
    /// edits one; each state a deployment ends in, to any environment, where absent (ADR-0130).
    pub deployments: Option<Deployments>,
    /// The credential an operator's `herald rerun --apply` re-runs a
    /// planned job with, apart from `token` and `app`: never read by a
    /// poll, a report or the server (ADR-0068). A stolen write credential
    /// re-runs without herald, so give it nothing but re-running.
    pub write: Option<Write>,
    /// How an operator signs in at the forge to apply a re-run, by its
    /// OAuth device flow; herald reads their permission on the repository
    /// with it right before each call (ADR-0068).
    pub sign_in: Option<SignIn>,
    /// How Approve on the post of a pull request acts (ADR-0098 decision
    /// 7): "page" opens its review page, and herald writes nothing;
    /// "as-person", on GitHub and GitLab, approves it as the person who
    /// presses it, signed in through `approve_sign_in`'s App or application,
    /// with their own token held for that one call. On GitLab that token
    /// holds the `api` scope, which reaches everything the person may do
    /// through GitLab's API, and herald revokes it at GitLab right after the
    /// call (ADR-0109). "as-herald", on GitLab, approves it as herald with
    /// `approve_bot`'s token, for a press by a person whose verified chat
    /// identity and role on the project allow it; with no `approve_bot`,
    /// Review is refused, naming the fix (ADR-0111). "as-herald" on GitLab
    /// and "page" elsewhere where absent.
    pub approve: Option<Approving>,
    /// The GitHub App or GitLab application a person signs in through where
    /// `approve = "as-person"`.
    pub approve_sign_in: Option<ApproveSignIn>,
    /// On GitLab, in place of `approve_sign_in`: each person approves with
    /// their own fine-grained personal access token holding "Merge
    /// Request: Approve", handed over once and kept sealed (ADR-0110).
    pub approve_token: Option<ApproveToken>,
    /// On GitLab, where Approve acts as herald: the bot account herald
    /// approves as, for a press by a person whose verified chat identity and
    /// role on the project allow it (ADR-0111). Whether GitLab counts the
    /// bot's approval towards a project's approval rules is not known until
    /// tried; the operator checks it on one merge request and decides
    /// whether the bot counts. herald does not read whether the presser is
    /// an eligible approver under the project's approval rules.
    pub approve_bot: Option<ApproveBot>,
    /// How a merge queue brings a pull request's branch up to date with
    /// its base through the forge: "merge" merges the base in, keeping the
    /// author's commits and signatures; "rebase" rebases the branch. GitLab
    /// offers a rebase alone; "rebase" there and "merge" elsewhere where
    /// absent (ADR-0087).
    pub update: Option<Update>,
}

/// Whether an override sets one of its keys.
type Sets = fn(&Override) -> bool;

const fn sets_project(chosen: &Override) -> bool {
    chosen.project.is_some()
}

const fn sets_signals(chosen: &Override) -> bool {
    chosen.signals.is_some()
}

const fn sets_prerelease(chosen: &Override) -> bool {
    chosen.prerelease.is_some()
}

const fn sets_routes(chosen: &Override) -> bool {
    chosen.routes.is_some()
}

const fn sets_routes_only(chosen: &Override) -> bool {
    chosen.routes_only.is_some()
}

const fn sets_areas(chosen: &Override) -> bool {
    chosen.areas.is_some()
}

const fn sets_codeowners(chosen: &Override) -> bool {
    chosen.codeowners.is_some()
}

const fn sets_codeowners_ref(chosen: &Override) -> bool {
    chosen.codeowners_ref.is_some()
}

/// Each key of an override that the narrowest glob naming a repository
/// gives it, and whether an override sets it.
const OVERRIDDEN: [(&str, Sets); 8] = [
    ("project", sets_project),
    ("signals", sets_signals),
    ("prerelease", sets_prerelease),
    ("routes", sets_routes),
    ("routes_only", sets_routes_only),
    ("areas", sets_areas),
    ("codeowners", sets_codeowners),
    ("codeowners_ref", sets_codeowners_ref),
];

/// Two of `globs` as narrow as each other that could both name one
/// repository, where two are.
fn tie(globs: &[Glob]) -> Option<(&Glob, &Glob)> {
    globs.iter().enumerate().find_map(|(at, glob)| {
        globs
            .iter()
            .skip(at + 1)
            .find(|other| other.specificity() == glob.specificity() && other.overlaps(glob))
            .map(|other| (glob, other))
    })
}

fn globs(texts: &[String]) -> Result<Vec<Glob>, String> {
    texts
        .iter()
        .map(|text| Glob::new(text).map_err(|error| error.to_string()))
        .collect()
}

impl SourceOptions {
    /// The names the schema shows `include` taking as an example.
    const INCLUDE: [&str; 1] = ["plugin-*"];
    /// The owner the schema shows as an example.
    const OWNER: &str = "nightworksio";
    /// The project template the schema shows as an example.
    const PROJECT: &str = "{{ repository.owner }}/{{ repository.name }}";
    /// The signals the schema shows as an example.
    const SIGNALS: [Signal; 2] = [Signal::Release, Signal::Tag];

    /// Whether the options are sound for a source on `forge`.
    ///
    /// # Errors
    ///
    /// When neither or both of `repository` and `owner` are given, either
    /// is not a path the forge names one by, an owner's key is given
    /// without `owner`, an owner source gives `missing`, a glob cannot be
    /// read, `most_members` is over its most, or `api` is not a web
    /// address.
    pub fn check(&self, forge: Forge) -> Result<(), String> {
        match (&self.repository, &self.owner) {
            (Some(repository), None) => self.repository_check(forge, repository)?,
            (None, Some(owner)) => self.owner_check(forge, owner)?,
            (Some(_), Some(_)) => {
                return Err("a source names either a repository or an owner; remove one".to_owned());
            }
            (None, None) => {
                return Err(format!(
                    "a source names a repository, as {}, or an owner",
                    forge.shape()
                ));
            }
        }
        self.missing_check()?;
        self.app_check(forge)?;
        self.hooks_check(forge)?;
        self.signals_check(forge)?;
        self.prefer_check()?;
        self.packages_check(forge)?;
        self.runs_check(forge)?;
        self.alerts_check(forge)?;
        self.pulls_check()?;
        self.issues_check(forge)?;
        self.milestones_check(forge)?;
        self.deployments_check(forge)?;
        self.write_check(forge)?;
        self.approve_check(forge)?;
        self.update_check(forge)?;
        self.codeowners_check()?;
        match &self.api {
            Some(api) if !api_url(api) => Err(format!(
                "{} is not a web address; give the API's base URL, such as https://forge.example/api/v1",
                herald_core::quoted_url(api)
            )),
            _ => self.reading(forge).check(PARSE_LIMIT),
        }
    }

    fn repository_check(&self, forge: Forge, repository: &str) -> Result<(), String> {
        if !path_of_names(repository, forge.names()) {
            return Err(format!(
                "\"{repository}\" is not a repository; give it as {}, of letters, digits, '.', '_' and '-'",
                forge.shape()
            ));
        }
        match self.owned().first() {
            Some(key) => Err(format!(
                "{key} chooses among an owner's repositories; give owner in place of repository, or remove {key}"
            )),
            None => Ok(()),
        }
    }

    /// How a poll of the source reads, its cursor remembering every
    /// identity a poll may record of the signals whose listings tell an
    /// item by its identity alone (ADR-0128).
    #[must_use]
    pub fn reading(&self, forge: Forge) -> Reading {
        let reading =
            Reading::of(self.page, self.remembered, self.parse, PARSE_LIMIT).paging(self.pages);
        let listed = reading.reach(self.identified_listings(forge), self.identified_beside());
        reading.listing(listed, self.remembered)
    }

    /// How many listings a poll on `forge` reads back page by page whose
    /// items it tells by their identity alone: GitLab's releases, which
    /// their author dates, tags, deployments, and each listing of runs.
    pub(crate) fn identified_listings(&self, forge: Forge) -> usize {
        let runs = self.run_choice();
        [
            forge == Forge::GitLab && self.may_take(Signal::Release),
            self.may_take(Signal::Tag),
            self.may_take(Signal::Deployment),
        ]
        .into_iter()
        .filter(|taken| *taken)
        .count()
        .saturating_add(if self.may_take(Signal::Run) {
            usize::from(runs.reads(RunFrom::Actions)).saturating_add(
                crate::runs::CHECKS_LISTINGS * usize::from(runs.reads(RunFrom::Checks)),
            )
        } else {
            0
        })
    }

    /// How many identities a poll records beside its listings read back:
    /// each tag of each image it reads through the registry, or each
    /// package entry one listing reads where it may read an image's tags,
    /// and each milestone.
    pub(crate) fn identified_beside(&self) -> usize {
        let packages = if !self.may_take(Signal::Package) {
            0
        } else if self.pulls() {
            self.packages.len().saturating_mul(self.most_tags().get())
        } else if self.may_take_images() {
            self.most_packages().get()
        } else {
            0
        };
        let milestones = if self.may_take(Signal::Milestone) {
            self.milestone_choice().most
        } else {
            0
        };
        packages.saturating_add(milestones)
    }
}

mod alerts;
mod app;
mod approving;
mod codeowners;
mod deployments;
mod discovery;
mod hooks;
mod issues;
mod merging;
mod milestones;
mod missing;
mod overrides;
mod owner;
mod packages;
mod pulls;
mod runs;
mod signals;
mod teams;
#[cfg(test)]
mod tests;
mod transport;
mod write;
