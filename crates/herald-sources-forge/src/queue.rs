//! A repository's open pull requests as a view reads them: whose turn each
//! is, from its reviews, checks and mergeability.

use std::collections::BTreeSet;

use herald_core::{Association, Pull, Visibility};
use herald_kinds::{Asked, Unpolled};
use herald_ports::{DynHttp, Erased, Http as _, Request};

use crate::forge::authorized;
use crate::limited::checked;
use crate::{Forge, Origin, Token};

pub(crate) mod advisory;
mod base;
pub(crate) mod capacity;
mod codeowners;
mod detail;
pub(crate) use detail::{FILES, File, changed, files_path};
mod github;
mod gitlab;
mod listing;
pub(crate) mod merging;
mod reconcile;
mod rerun;

pub(crate) use rerun::planned;

/// The body of the answer from `origin`'s forge to `request`, read as
/// `what`.
async fn asked(
    origin: &Origin,
    http: &Erased<'_, dyn DynHttp + '_>,
    request: Request,
    what: &'static str,
) -> Result<Vec<u8>, Unpolled> {
    let answer = http.send(request).await.map_err(Unpolled::unreachable)?;
    checked(origin.forge(), what, &answer)?;
    Ok(answer.body)
}
mod scope;
pub(crate) mod teams;
mod trains;

pub(crate) use scope::{Scoped, scope_cost};

pub(crate) use base::{PIPELINE_FAILED, PIPELINE_PASSED};
pub(crate) use gitlab::{PIPELINE, forge_turn};

/// A pull request's milestone, as every forge names it in a pull request.
#[derive(serde::Deserialize)]
pub(crate) struct Titled {
    pub(crate) title: String,
}

/// The most open pull requests one page lists, on every forge.
pub const PAGE: usize = 100;

pub use herald_kinds::{MOST_OPEN, MOST_PULLS};

/// The requests each pull request read in full takes: its reviews and its
/// head's checks.
pub const PER_PULL: usize = 2;

/// What a failed check or status ends in, on every forge, ignoring case.
pub(crate) const FAILED: [&str; 6] = [
    "FAILURE",
    "TIMED_OUT",
    "CANCELLED",
    "ACTION_REQUIRED",
    "STARTUP_FAILURE",
    "ERROR",
];

/// The associations GitHub names a reviewer by whose review decides, as
/// its review decision counts them.
const TRUSTED: [Association; 3] = [
    Association::Owner,
    Association::Member,
    Association::Collaborator,
];

/// Whether GitHub's association `named` is one whose review decides.
pub(crate) fn trusted(named: &str) -> bool {
    Association::of_github(named).is_some_and(|association| TRUSTED.contains(&association))
}

/// Whether `state` is one a failed check ends in, ignoring case.
pub(crate) fn failed(state: &str) -> bool {
    FAILED.iter().any(|named| named.eq_ignore_ascii_case(state))
}

/// How a repository's open pull requests are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadPath {
    /// GitHub's GraphQL, a page at a time, everything a view needs in each.
    Graphql,
    /// GitLab's listing, everything a view needs in each page.
    Listing,
    /// A REST listing, then each pull request's reviews and checks.
    Detailed,
}

impl ReadPath {
    /// The path a repository on `forge` is read by, `tokened` where its
    /// source reads with a token: GitHub's GraphQL needs one.
    #[must_use]
    pub const fn of(forge: Forge, tokened: bool) -> Self {
        match (forge, tokened) {
            (Forge::GitHub, true) => Self::Graphql,
            (Forge::GitLab, _) => Self::Listing,
            (Forge::GitHub | Forge::Forgejo, false) | (Forge::Forgejo, true) => Self::Detailed,
        }
    }

    /// Its name, as doctor shows it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Graphql => "graphql",
            Self::Listing => "listing",
            Self::Detailed => "rest",
        }
    }

    /// The most requests a round of it takes for a repository listing at
    /// most `most_open` and reading at most `most_pulls` in full.
    #[must_use]
    pub fn most_requests(self, most_open: usize, most_pulls: usize) -> usize {
        let pages = most_open.div_ceil(PAGE);
        match self {
            Self::Graphql | Self::Listing => pages,
            Self::Detailed => pages + most_pulls.min(most_open) * PER_PULL,
        }
    }
}

/// How a repository's open pull requests are listed.
#[derive(Debug, Clone, Copy)]
pub struct Opened<'a> {
    /// The repository.
    pub origin: &'a Origin,
    /// What it reads with.
    pub token: Option<&'a Token>,
    /// The project its pull requests are shown as.
    pub project: &'a str,
    /// The GraphQL endpoint, on GitHub.
    pub graphql: &'a str,
    /// Who may see it, where its source knows; else the listing says, or it
    /// is taken as private.
    pub visibility: Option<Visibility>,
    /// The most it lists.
    pub most_open: usize,
    /// The most it reads in full, where each takes requests of its own;
    /// those past it read as unknown.
    pub most_pulls: usize,
    /// Whether a REST listing read without a token takes who may see the
    /// repository from what the listing states, where its source does not
    /// know, rather than taking each row as private (ADR-0062).
    pub stated: bool,
    /// Whether each pull request read in full has the paths its head
    /// changes read too (ADR-0063).
    pub files: bool,
    /// Whether each pull request has its merge queue entry read too:
    /// through GitHub's GraphQL with it, or GitLab's merge trains by one
    /// request (ADR-0078).
    pub queue: bool,
}

/// What a page names its pull requests by: the project they are shown as,
/// the repository's full path, and who may see it where that is known.
pub(crate) type Named<'a> = (&'a str, &'a str, Option<Visibility>);

/// The pull requests a GraphQL answer names a renamed file of, each its
/// repository's full path and its number: GraphQL names no renamed
/// file's old path, which their changed files over REST name (ADR-0063).
pub(crate) type Renamed = BTreeSet<(String, u64)>;

/// A page of open pull requests, where the next begins, the forge's id of
/// their repository and who may see it, where the page names them, and
/// those of them naming a renamed file, where GraphQL read them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    pub(crate) pulls: Vec<Pull>,
    pub(crate) next: Option<String>,
    pub(crate) repository: Option<String>,
    pub(crate) visibility: Option<Visibility>,
    pub(crate) renamed: Renamed,
}

/// Those of `pulls` that `renamed` holds, the first `most` of them, to
/// read the old paths of; each past them is left with its paths not read
/// whole (ADR-0063).
fn renaming<'p>(pulls: &'p mut [Pull], renamed: &Renamed, most: usize) -> Vec<&'p mut Pull> {
    let mut read = Vec::new();
    for pull in pulls
        .iter_mut()
        .filter(|pull| renamed.contains(&(pull.repository.clone(), pull.number)))
    {
        if read.len() < most {
            read.push(pull);
        } else if let Some(files) = pull.files.as_mut() {
            files.whole = false;
        }
    }
    read
}

/// Whether a listing on `forge` has a page after `page`: GitHub and GitLab
/// fill every page but the last, and Forgejo's ends at an empty one.
fn listed_more(forge: Forge, page: &Page) -> bool {
    match forge {
        Forge::GitHub | Forge::GitLab => page.pulls.len() >= PAGE,
        Forge::Forgejo => !page.pulls.is_empty(),
    }
}

impl Opened<'_> {
    /// The path it reads by.
    #[must_use]
    pub const fn read_path(&self) -> ReadPath {
        ReadPath::of(self.origin.forge(), self.token.is_some())
    }

    /// The request for the page after `after`.
    fn request(&self, after: Option<&str>, number: usize) -> Result<Request, Unpolled> {
        let forge = self.origin.forge();
        match self.read_path() {
            ReadPath::Graphql => Ok(authorized(
                forge,
                github::request(self.graphql, self.origin.path(), after, self.ask()),
                self.token,
            )),
            ReadPath::Listing => self.origin.get(&gitlab::path(number), self.token),
            ReadPath::Detailed => self.origin.get(&listing::path(forge, number), self.token),
        }
    }

    /// The page `body` holds.
    fn read(&self, body: &[u8]) -> Result<Page, herald_wire::SourceError> {
        let parse = self.origin.reading().parse;
        let named = (self.project, self.origin.path(), self.visibility);
        match self.read_path() {
            ReadPath::Graphql => github::page(body, parse, named),
            ReadPath::Listing => gitlab::page(body, parse, named),
            ReadPath::Detailed => listing::page(self.what(), body, parse, named),
        }
    }

    /// The body of the answer to `request`, read as `what`.
    async fn asked(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        request: Request,
        what: &'static str,
    ) -> Result<Vec<u8>, Unpolled> {
        asked(self.origin, http, request, what).await
    }

    /// `pull` with its reviews and its head's checks read.
    async fn detailed(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: &mut Pull,
    ) -> Result<(), Unpolled> {
        let forge = self.origin.forge();
        let parse = self.origin.reading().parse;
        let asked = self
            .origin
            .get(&detail::reviews_path(forge, pull.number), self.token)?;
        let body = self.asked(http, asked, detail::REVIEWS).await?;
        let requested = pull.review == herald_core::Review::Requested;
        pull.review =
            detail::reviews(forge, &body, parse, requested).map_err(Unpolled::unreadable)?;
        if let Some(sha) = pull.head.as_deref() {
            let asked = self
                .origin
                .get(&detail::checks_path(forge, sha), self.token)?;
            let body = self.asked(http, asked, detail::CHECKS).await?;
            pull.checks = detail::checks(forge, &body, parse).map_err(Unpolled::unreadable)?;
        }
        self.changed(http, pull).await
    }

    /// `pull` with the paths its head changes read, where it reads them.
    async fn changed(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: &mut Pull,
    ) -> Result<(), Unpolled> {
        if self.files {
            pull.files = Some(self.files_of(http, pull.number).await?);
        }
        Ok(())
    }

    /// `pulls`, as GitLab's listing read them, with the paths the first of
    /// them change and each one's merge train entry, where it reads them
    /// and lists any.
    async fn furthered(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pulls: &mut [Pull],
    ) -> Result<(), Unpolled> {
        for pull in pulls.iter_mut().take(self.most_pulls) {
            self.changed(http, pull).await?;
        }
        if self.queue && !pulls.is_empty() {
            trains::trained(http, (self.origin, self.token), pulls).await?;
        }
        Ok(())
    }

    /// `pull`, read through GraphQL naming a renamed file, with the old
    /// path of each renamed file its first page of changed files over REST
    /// names (ADR-0063).
    async fn renamed(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: &mut Pull,
    ) -> Result<(), Unpolled> {
        let read = self.files_of(http, pull.number).await?;
        if let Some(files) = pull.files.as_mut() {
            files.whole |= read.whole;
            files.paths.extend(read.paths);
        }
        Ok(())
    }

    /// `pulls`, read through GraphQL, with the old paths of the renamed
    /// files of those `renamed` holds, at most `most_pulls` of them.
    async fn renames_read(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pulls: &mut [Pull],
        renamed: &Renamed,
    ) -> Result<(), Unpolled> {
        for pull in renaming(pulls, renamed, self.most_pulls) {
            self.renamed(http, pull).await?;
        }
        Ok(())
    }

    /// The paths pull request `number` changes, its first page of them.
    ///
    /// # Errors
    ///
    /// Where the page could not be asked or read.
    pub async fn files_of(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        number: u64,
    ) -> Result<herald_core::Changed, Unpolled> {
        let path = detail::files_path(self.origin.forge(), number);
        let asked = self.origin.get(&path, self.token)?;
        let body = self.asked(http, asked, detail::FILES).await?;
        let parse = self.origin.reading().parse;
        detail::files(&body, parse).map_err(Unpolled::unreadable)
    }

    /// How its GraphQL requests read their answers.
    const fn ask(&self) -> github::Ask {
        github::Ask {
            parse: self.origin.reading().parse,
            files: self.files,
            queue: self.queue,
        }
    }

    /// Its open pull requests, at most `most`, asked through `http` a page
    /// at a time.
    ///
    /// # Errors
    ///
    /// Where a page could not be asked or read.
    pub async fn pulls(&self, http: &Erased<'_, dyn DynHttp + '_>) -> Result<Vec<Pull>, Unpolled> {
        let what = self.what();
        let mut pulls = Vec::new();
        let mut renamed = Renamed::new();
        let mut after: Option<String> = None;
        for number in 1..=self.most_open.div_ceil(PAGE) {
            let asked = self.request(after.as_deref(), number)?;
            let body = self.asked(http, asked, what).await?;
            let mut page = self.read(&body).map_err(Unpolled::unreadable)?;
            let more = if self.read_path() == ReadPath::Graphql {
                page.next.is_some()
            } else {
                listed_more(self.origin.forge(), &page)
            };
            let states = self.stated && self.token.is_none() && self.visibility.is_none();
            if let Some(stated) = page.visibility.filter(|_| states) {
                for pull in &mut page.pulls {
                    pull.visibility = stated;
                }
            }
            pulls.extend(page.pulls);
            renamed.extend(page.renamed);
            after = page.next;
            if !more {
                break;
            }
        }
        pulls.truncate(self.most_open);
        match self.read_path() {
            ReadPath::Detailed => {
                for (read, pull) in pulls.iter_mut().enumerate() {
                    if read < self.most_pulls {
                        self.detailed(http, pull).await?;
                    } else {
                        pull.unread = true;
                    }
                }
            }
            ReadPath::Listing => self.furthered(http, &mut pulls).await?,
            ReadPath::Graphql => self.renames_read(http, &mut pulls, &renamed).await?,
        }
        Ok(pulls)
    }

    /// What its listing is read as.
    const fn what(&self) -> &'static str {
        match self.origin.forge() {
            Forge::GitHub if self.token.is_some() => github::WHAT,
            Forge::GitHub => listing::GITHUB,
            Forge::GitLab => gitlab::WHAT,
            Forge::Forgejo => listing::FORGEJO,
        }
    }
}

/// A source's one repository, its open pull requests read for a view.
#[derive(Debug, Clone)]
pub struct Queued {
    /// The repository.
    pub origin: Origin,
    /// What it reads with.
    pub token: Option<Token>,
    /// The project its pull requests are shown as.
    pub project: String,
    /// The GraphQL endpoint, on GitHub.
    pub graphql: String,
}

impl Queued {
    /// How its open pull requests are listed, as `asked`.
    const fn asking(&self, asked: Asked<'_>) -> Opened<'_> {
        Opened {
            origin: &self.origin,
            token: self.token.as_ref(),
            project: self.project.as_str(),
            graphql: self.graphql.as_str(),
            visibility: None,
            most_open: asked.most.open,
            most_pulls: asked.most.pulls,
            stated: asked.stated,
            files: asked.files,
            queue: asked.queue,
        }
    }
}

impl herald_kinds::Queue for Queued {
    fn scoped(&self) -> bool {
        false
    }

    fn holds(&self, repository: &str) -> bool {
        self.origin.path().eq_ignore_ascii_case(repository)
    }

    fn advisories<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        _: (Asked<'a>, &'a [&'a str]),
        (advising, at): (herald_core::Advising, jiff::Timestamp),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Advisories, Unpolled>> {
        Box::pin(async move {
            let reader = advisory::Reader {
                origin: &self.origin,
                token: self.token.as_ref(),
            };
            let holder = advisory::Holder::Repository(self.origin.path());
            reader
                .read(&Erased(http), (holder, &|_| None), (advising.most, at))
                .await
        })
    }

    fn capacity<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (_, shown): (Asked<'a>, &'a [&'a str]),
        capacity: herald_core::Capacity,
    ) -> herald_ports::Boxed<'a, Result<herald_core::Overviews, Unpolled>> {
        Box::pin(async move {
            let unshown = capacity == herald_core::Capacity::Shown
                && !shown.iter().any(|path| self.holds(path));
            if unshown {
                return Ok(capacity::counted(Vec::new()));
            }
            self.asking(Asked::default())
                .capacity(&Erased(http), herald_core::Visibility::Private)
                .await
        })
    }

    fn planned<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (_, head, check): (&'a str, &'a str, &'a str),
        most: usize,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::Plan, Unpolled>> {
        Box::pin(async move {
            self.asking(Asked::default())
                .planned(&Erased(http), (head, check), most)
                .await
        })
    }

    fn changed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (_, number): (&'a str, u64),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Changed, Unpolled>> {
        Box::pin(async move {
            self.asking(Asked::default())
                .files_of(&Erased(http), number)
                .await
        })
    }

    fn opened<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
    ) -> herald_ports::Boxed<'a, Result<Vec<Pull>, Unpolled>> {
        Box::pin(async move { self.asking(asked).pulls(&Erased(http)).await })
    }

    fn listed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
        validators: &'a [herald_core::Validators],
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::Relisted, Unpolled>> {
        Box::pin(async move { self.asking(asked).relisted(&Erased(http), validators).await })
    }

    fn completed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
        pulls: Vec<Pull>,
    ) -> herald_ports::Boxed<'a, Result<Vec<Pull>, Unpolled>> {
        Box::pin(async move { self.asking(asked).completed(&Erased(http), pulls).await })
    }

    fn repository(&self) -> Option<&str> {
        Some(self.origin.path())
    }

    fn codeowners<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (_, reference): (&'a str, Option<&'a str>),
        codeowning: (
            &'a herald_kinds::Codeowning,
            Option<&'a herald_core::KeptCodeowners>,
        ),
    ) -> herald_ports::Boxed<'a, Result<Option<herald_kinds::Found>, Unpolled>> {
        Box::pin(async move {
            let reading = (&self.origin, self.token.as_ref());
            codeowners::found(&Erased(http), reading, reference, codeowning).await
        })
    }

    fn named<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        name: &'a str,
    ) -> herald_ports::Boxed<'a, Result<herald_core::AreaKind, Unpolled>> {
        Box::pin(async move {
            codeowners::named(&Erased(http), (&self.origin, self.token.as_ref()), name).await
        })
    }

    fn milestone_groups(&self) -> Option<&str> {
        None
    }

    fn milestoned<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        read: (&'a herald_core::Headed, &'a herald_core::Glob),
        asked: (herald_core::HeaderRead, jiff::Timestamp),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Header, Unpolled>> {
        Box::pin(async move {
            let reading = (&self.origin, self.token.as_ref());
            crate::milestones::header(&Erased(http), reading, read, asked).await
        })
    }

    fn based<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (_, branch): (&'a str, &'a str),
        kept: Option<&'a herald_core::KeptBase>,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::BaseFound, Unpolled>> {
        Box::pin(async move {
            let reading = (&self.origin, self.token.as_ref());
            base::based(&Erased(http), reading, branch, kept).await
        })
    }

    fn team_owner(&self) -> String {
        let owner = teams::owner_of(self.origin.forge(), self.origin.path());
        format!("{} {owner}", self.origin.api())
    }

    fn teams<'a>(
        &'a self,
        http: &'a dyn DynHttp,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::Teamed, Unpolled>> {
        Box::pin(async move {
            let owner = teams::owner_of(self.origin.forge(), self.origin.path());
            let reading = (&self.origin, self.token.as_ref());
            teams::teams(&Erased(http), reading, owner).await
        })
    }
}

/// What reading at most `most` open pull requests of a repository on
/// `forge` costs each round, `tokened` where its source reads with a token.
#[must_use]
pub fn cost(forge: Forge, tokened: bool, most: herald_kinds::Most) -> herald_kinds::QueueCost {
    let path = ReadPath::of(forge, tokened);
    herald_kinds::QueueCost {
        path: path.name(),
        requests: path.most_requests(most.open, most.pulls),
        detailed: matches!(path, ReadPath::Detailed),
        mergeability: !matches!((forge, path), (Forge::GitHub, ReadPath::Detailed)),
        scoped: false,
        files: files_cost(path, most),
        renames: renames_cost(path, most),
        queue: queue_read(forge, tokened, 1),
    }
}

/// Why a GitHub source read without a token reads no merge queue entry.
const UNTOKENED: &str = "GitHub's merge queue is read through GraphQL, with a token, which this source does not read with";

/// Why a Forgejo source reads no merge queue entry.
const UNQUEUED: &str = "Forgejo and Gitea have no merge queue";

/// How a source on `forge`, `tokened` where it reads with a token, reads
/// its pull requests' merge queue entries: on GitHub with each through
/// GraphQL, on GitLab by at most `projects` requests a round for their
/// merge trains (ADR-0078).
pub(crate) const fn queue_read(
    forge: Forge,
    tokened: bool,
    projects: usize,
) -> herald_kinds::QueueRead {
    match (forge, tokened) {
        (Forge::GitHub, true) => herald_kinds::QueueRead::WithEach,
        (Forge::GitHub, false) => herald_kinds::QueueRead::Unread(UNTOKENED),
        (Forge::GitLab, _) => herald_kinds::QueueRead::Requests(projects),
        (Forge::Forgejo, _) => herald_kinds::QueueRead::Unread(UNQUEUED),
    }
}

/// The most requests reading the paths each pull request's head changes
/// adds a round on `path`, reading at most `most`: none on GitHub's
/// GraphQL, which reads them with each pull request, and one for each
/// pull request read in full elsewhere (ADR-0063).
fn files_cost(path: ReadPath, most: herald_kinds::Most) -> usize {
    match path {
        ReadPath::Graphql => 0,
        ReadPath::Listing | ReadPath::Detailed => most.pulls.min(most.open),
    }
}

/// The most requests reading the old paths of renamed files adds a round
/// on `path`, reading at most `most`: one for each pull request GitHub's
/// GraphQL names a renamed file of, at most one for each it would read in
/// full, and none elsewhere, whose changed files name them (ADR-0063).
fn renames_cost(path: ReadPath, most: herald_kinds::Most) -> usize {
    match path {
        ReadPath::Graphql => most.pulls.min(most.open),
        ReadPath::Listing | ReadPath::Detailed => 0,
    }
}

#[cfg(test)]
mod tests;
