//! An owner's open pull requests as a view reads them: one query over the
//! owner's repositories, each pull request kept only where it is of a
//! repository the owner's selection takes, named and seen as its
//! membership record says (ADR-0062).

use std::collections::BTreeSet;

use herald_core::{Listed, Owner, Pull, Validators, Visibility};
use herald_kinds::{Asked, Expand as _, Most, Relisted, Scope, Unpolled};
use lunarlight_forge::{Limits, Located, PullRequest};
use lunarlight_http::DynHttp;

use super::reconcile::Paged;
use super::{Opened, PAGE, PER_PULL, ReadPath, Renamed, github, gitlab, listing};
use crate::asked::{found, needed, polled};
use crate::forge::{OWNER, whole};
use crate::owner::Owned;
use crate::{Forge, Origin, SourceOptions, Token};

mod advised;
mod pushed;

/// The most results GitHub's search lists of one query.
pub(crate) const SEARCHED: usize = 1000;

/// What GitHub's search of an owner's open pull requests is read as.
const GITHUB: &str = "GitHub's search of an owner's open pull requests";

/// What Forgejo's search of an owner's open pull requests is read as.
const FORGEJO: &str = "Forgejo's search of an owner's open pull requests";

/// An owner source's repositories, their open pull requests read for a
/// view.
#[derive(Debug)]
pub(crate) struct Scoped {
    /// The owner on its forge, whose API every request is under.
    root: Origin,
    /// How each repository is asked.
    options: SourceOptions,
    /// The owner.
    owner: String,
    /// What it reads with.
    token: Option<Token>,
    /// The GraphQL endpoint, on GitHub.
    graphql: String,
    /// What names each repository's project.
    owned: Owned,
}

impl Scoped {
    /// The repositories of `owner` on `forge`, asked as `options` say with
    /// `token`, named by `owned`, read through `graphql` on GitHub.
    pub(crate) fn new(
        (forge, owner): (Forge, &str),
        options: &SourceOptions,
        token: Option<Token>,
        (graphql, naming): (String, Owned),
    ) -> Self {
        Self {
            root: Origin::new(forge, options, owner),
            options: options.clone(),
            owner: owner.to_owned(),
            token,
            graphql,
            owned: naming,
        }
    }

    /// The forge.
    const fn forge(&self) -> Forge {
        self.root.forge()
    }

    /// What its forge's query over an owner's open pull requests is read as.
    const fn what(&self) -> &'static str {
        match self.forge() {
            Forge::GitHub => GITHUB,
            Forge::GitLab => gitlab::WHAT,
            Forge::Forgejo => FORGEJO,
        }
    }

    /// The owner, of the kind `owner`, as its forge's API is asked of it
    /// through Lunarlight's client within `limits`.
    ///
    /// # Errors
    ///
    /// Where its name names nothing in a URL path (ADR-0067).
    fn owner(&self, owner: Owner, limits: Limits) -> Result<lunarlight_forge::Owner, Unpolled> {
        whole(&self.owner, OWNER)?;
        let asked = self
            .root
            .reached(self.token.as_ref(), limits)
            .and_then(|api| match owner {
                Owner::Organization => api.organization(&self.owner),
                Owner::User => api.user(&self.owner),
            });
        polled(OWNER, asked)
    }

    /// `located`, named and seen as the member of `members` its repository
    /// is, where one is: by its path on GitHub, whose search names no id of
    /// it, and by its id elsewhere.
    fn placed(
        &self,
        members: &[Listed],
        located: &Located<PullRequest>,
    ) -> Option<Result<Pull, Unpolled>> {
        let id = located.repository_id().map(|id| id.to_string());
        let member = members.iter().find(|member| match self.forge() {
            Forge::GitHub => located
                .repository()
                .is_some_and(|path| member.path.eq_ignore_ascii_case(path)),
            Forge::GitLab | Forge::Forgejo => id.as_ref() == Some(&member.id),
        })?;
        let named = (self.project(member), member.path.as_str());
        let read = (self.forge(), self.what());
        let pull = listing::pull(read, located.item(), (&named.0, named.1), member.visibility);
        Some(pull.map_err(Unpolled::unreadable))
    }

    /// The project `member`'s pull requests are shown as: as its source
    /// names its releases' project, or its name where that cannot be told.
    fn project(&self, member: &Listed) -> String {
        self.owned.project(member).unwrap_or(member.name.clone())
    }

    /// The repository at `path`, asked as the source asks its owner.
    fn origin(&self, path: &str) -> Origin {
        Origin::new(self.forge(), &self.options, path)
    }

    /// How the repository `origin`, shown as `project` and seen by
    /// `visibility`, is read, at most `most` of it, each pull request's
    /// changed paths too where `files` says.
    fn reading<'a>(
        &'a self,
        origin: &'a Origin,
        (project, visibility): (&'a str, Visibility),
        (most, files): (Most, bool),
    ) -> Opened<'a> {
        Opened {
            origin,
            token: self.token.as_ref(),
            project,
            graphql: self.graphql.as_str(),
            visibility: Some(visibility),
            most_open: most.open,
            most_pulls: most.pulls,
            stated: false,
            files,
            queue: false,
        }
    }

    /// The open pull requests of each of `members`, each repository listed
    /// on its own until `most.open` are, unconditionally.
    async fn each_member(
        &self,
        http: &(dyn DynHttp + '_),
        most: Most,
        members: &[Listed],
    ) -> Result<Relisted, Unpolled> {
        let mut pulls = Vec::new();
        for member in members {
            let left = most.open.saturating_sub(pulls.len());
            if left == 0 {
                break;
            }
            let origin = self.origin(&member.path);
            let project = self.project(member);
            let most = Most {
                open: left,
                pulls: most.pulls,
            };
            let opened = self.reading(&origin, (&project, member.visibility), (most, false));
            pulls.extend(opened.relisted(http, &[]).await?.pulls());
        }
        Ok(Relisted::Listed {
            pulls,
            repository: None,
            visibility: None,
            validators: Vec::new(),
        })
    }

    /// The open pull requests of the repositories `scope` holds, at most
    /// `most.open`, each read as far as its listing reads it, asked through
    /// `http` conditional on `kept`: one query over them, or each
    /// repository's own listing where the forge has no such query for the
    /// owner or GitHub's search finds more than it lists.
    ///
    /// # Errors
    ///
    /// Where a page could not be asked or read.
    async fn relisted(
        &self,
        http: &(dyn DynHttp + '_),
        (most, scope): (Most, Scope<'_>),
        kept: &[Validators],
    ) -> Result<Relisted, Unpolled> {
        let forge = self.forge();
        if (forge, scope.owner) == (Forge::GitLab, Owner::User) {
            return self.each_member(http, most, scope.members).await;
        }
        let what = self.what();
        let owner = self.owner(scope.owner, self.root.one_page(PAGE))?;
        let query = Paged {
            forge,
            what,
            pages: queried(forge, most.open).div_ceil(PAGE),
            list: polled(what, owner.open_pulls())?,
        };
        let Some((pages, validators)) = query.relisted(http, kept).await? else {
            return Ok(Relisted::Unchanged);
        };
        if let Some(first) = pages.first().filter(|_| forge == Forge::GitHub) {
            let total = needed(what, first.total()).map_err(Unpolled::unreadable)?;
            if usize::try_from(total).is_ok_and(|total| total > SEARCHED) {
                return self.each_member(http, most, scope.members).await;
            }
        }
        let mut pulls = pages
            .iter()
            .flat_map(lunarlight_forge::Listed::items)
            .filter_map(|located| self.placed(scope.members, located))
            .collect::<Result<Vec<Pull>, _>>()?;
        pulls.truncate(most.open);
        Ok(Relisted::Listed {
            pulls,
            repository: None,
            visibility: None,
            validators,
        })
    }

    /// `pulls`, each of a repository of the owner as its listing found it,
    /// read in full: as listed on GitLab, whose listing reads them so;
    /// through GitHub's GraphQL a page of them a request, across
    /// repositories; else each one's reviews and checks, and first itself
    /// where its listing named no head, at most `most.pulls` of them and
    /// the rest read as unknown; each one's changed paths too where `files`
    /// says, on GitLab at most `most.pulls` of them, and through GraphQL
    /// the old paths of renamed files over REST, at most `most.pulls` of
    /// them (ADR-0063); each one's merge queue
    /// entry too where `queue` says, through GraphQL with it or on GitLab
    /// by one request a project (ADR-0078).
    ///
    /// # Errors
    ///
    /// Where one could not be asked or read.
    async fn read_in_full(
        &self,
        http: &(dyn DynHttp + '_),
        (most, files, queue): (Most, bool, bool),
        pulls: Vec<Pull>,
    ) -> Result<Vec<Pull>, Unpolled> {
        let path = ReadPath::of(self.forge(), self.token.is_some());
        if path == ReadPath::Graphql {
            return self.batched(http, pulls, (most, files, queue)).await;
        }
        let mut read = Vec::with_capacity(pulls.len());
        for (place, mut pull) in pulls.into_iter().enumerate() {
            if place < most.pulls {
                self.detailed(http, &mut pull, (path, files)).await?;
            } else if path == ReadPath::Detailed {
                pull.unread = true;
            }
            read.push(pull);
        }
        if queue && path == ReadPath::Listing {
            let repositories: BTreeSet<String> =
                read.iter().map(|pull| pull.repository.clone()).collect();
            for repository in repositories {
                let origin = self.origin(&repository);
                let held = read.iter_mut().filter(|pull| pull.repository == repository);
                super::trains::trained(http, (&origin, self.token.as_ref()), held).await?;
            }
        }
        Ok(read)
    }

    /// `pull` read further on `path`: its changed paths alone where `files`
    /// says on GitLab, whose listing read the rest; else its head where its
    /// listing named none, then its reviews, its head's checks and, where
    /// `files` says, its changed paths.
    async fn detailed(
        &self,
        http: &(dyn DynHttp + '_),
        pull: &mut Pull,
        (path, files): (ReadPath, bool),
    ) -> Result<(), Unpolled> {
        let origin = self.origin(&pull.repository);
        let project = pull.project.clone();
        let reading = (Most::default(), files);
        let opened = self.reading(&origin, (&project, pull.visibility), reading);
        if path == ReadPath::Listing {
            return opened.changed(http, pull).await;
        }
        if pull.head.is_none() {
            let what = opened.what();
            let asked = origin.paged(self.token.as_ref(), PAGE)?.pull(pull.number);
            let read: PullRequest = found(http, what, asked).await?;
            let named = (pull.project.as_str(), pull.repository.as_str());
            let read = listing::pull((self.forge(), what), &read, named, pull.visibility)
                .map_err(Unpolled::unreadable)?;
            listing::head(pull, read);
        }
        opened.detailed(http, pull).await
    }

    /// `pulls` read in full through GitHub's GraphQL, a page of them a
    /// request, each request asking for every repository its page holds,
    /// and the old paths of renamed files over REST, at most `most.pulls`
    /// of them (ADR-0063).
    async fn batched(
        &self,
        http: &(dyn DynHttp + '_),
        mut pulls: Vec<Pull>,
        (most, files, queue): (Most, bool, bool),
    ) -> Result<Vec<Pull>, Unpolled> {
        pulls.sort_by(|one, other| one.repository.cmp(&other.repository));
        let ask = github::Ask { files, queue };
        let mut read = Vec::with_capacity(pulls.len());
        let mut renamed = Renamed::new();
        for chunk in pulls.chunks(PAGE) {
            let mut groups: Vec<(&str, Vec<u64>)> = Vec::new();
            let mut named = Vec::new();
            for pull in chunk {
                match groups.last_mut() {
                    Some((path, numbers)) if *path == pull.repository => numbers.push(pull.number),
                    _ => {
                        groups.push((&pull.repository, vec![pull.number]));
                        named.push((
                            pull.project.as_str(),
                            pull.repository.as_str(),
                            Some(pull.visibility),
                        ));
                    }
                }
            }
            let reading = (&self.root, self.token.as_ref(), self.graphql.as_str());
            let data = super::graphed(http, reading, github::scoping(&groups, ask)).await?;
            let (pulls, found) = github::scoped(data, &named).map_err(Unpolled::unreadable)?;
            read.extend(pulls);
            renamed.extend(found);
        }
        for pull in super::renaming(&mut read, &renamed, most.pulls) {
            let origin = self.origin(&pull.repository);
            let project = pull.project.clone();
            let opened = self.reading(
                &origin,
                (&project, pull.visibility),
                (Most::default(), files),
            );
            opened.renamed(http, pull).await?;
        }
        Ok(read)
    }
}

impl herald_kinds::Queue for Scoped {
    fn scoped(&self) -> bool {
        true
    }

    fn holds(&self, repository: &str) -> bool {
        repository.rsplit_once('/').is_some_and(|(holder, _)| {
            self.forge()
                .holds((&self.owner, self.options.subgroups()), holder)
        })
    }

    fn advisories<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (asked, shown): (Asked<'a>, &'a [&'a str]),
        advising: (herald_core::Advising, jiff::Timestamp),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Advisories, Unpolled>> {
        Box::pin(async move { self.advisories_of(http, (asked, shown), advising).await })
    }

    fn capacity<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (asked, shown): (Asked<'a>, &'a [&'a str]),
        capacity: herald_core::Capacity,
    ) -> herald_ports::Boxed<'a, Result<herald_core::Overviews, Unpolled>> {
        Box::pin(async move { self.capacity_of(http, (asked, shown), capacity).await })
    }

    fn planned<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (repository, head, check): (&'a str, &'a str, &'a str),
        most: usize,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::Plan, Unpolled>> {
        Box::pin(async move {
            let origin = self.origin(repository);
            let reading = (Most::default(), false);
            let opened = self.reading(&origin, ("", Visibility::Private), reading);
            opened.planned(http, (head, check), most).await
        })
    }

    fn changed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (repository, number): (&'a str, u64),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Changed, Unpolled>> {
        Box::pin(async move {
            let origin = self.origin(repository);
            let reading = (Most::default(), false);
            let opened = self.reading(&origin, ("", Visibility::Private), reading);
            opened.files_of(http, number).await
        })
    }

    fn opened<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
    ) -> herald_ports::Boxed<'a, Result<Vec<Pull>, Unpolled>> {
        Box::pin(async move {
            let Some(scope) = asked.scope else {
                return Ok(Vec::new());
            };
            let listed = self.relisted(&http, (asked.most, scope), &[]).await?;
            self.read_in_full(
                &http,
                (asked.most, asked.files, asked.queue),
                listed.pulls(),
            )
            .await
        })
    }

    fn listed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
        validators: &'a [Validators],
    ) -> herald_ports::Boxed<'a, Result<Relisted, Unpolled>> {
        Box::pin(async move {
            match asked.scope {
                Some(scope) => self.relisted(http, (asked.most, scope), validators).await,
                None => Ok(Relisted::Unchanged),
            }
        })
    }

    fn completed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        asked: Asked<'a>,
        pulls: Vec<Pull>,
    ) -> herald_ports::Boxed<'a, Result<Vec<Pull>, Unpolled>> {
        Box::pin(async move {
            self.read_in_full(http, (asked.most, asked.files, asked.queue), pulls)
                .await
        })
    }

    fn repository(&self) -> Option<&str> {
        None
    }

    fn codeowners<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (repository, reference): (&'a str, Option<&'a str>),
        codeowning: (
            &'a herald_kinds::Codeowning,
            Option<&'a herald_core::KeptCodeowners>,
        ),
    ) -> herald_ports::Boxed<'a, Result<Option<herald_kinds::Found>, Unpolled>> {
        Box::pin(async move {
            let origin = self.origin(repository);
            let reading = (&origin, self.token.as_ref());
            super::codeowners::found(http, reading, reference, codeowning).await
        })
    }

    fn named<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        name: &'a str,
    ) -> herald_ports::Boxed<'a, Result<herald_core::AreaKind, Unpolled>> {
        Box::pin(async move {
            let reading = (&self.root, self.token.as_ref());
            super::codeowners::named(http, reading, name).await
        })
    }

    fn milestone_groups(&self) -> Option<&str> {
        self.options
            .milestone_choice()
            .group
            .then_some(self.owner.as_str())
    }

    fn milestoned<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (headed, glob): (&'a herald_core::Headed, &'a herald_core::Glob),
        asked: (herald_core::HeaderRead, jiff::Timestamp),
    ) -> herald_ports::Boxed<'a, Result<herald_core::Header, Unpolled>> {
        Box::pin(async move {
            let member = (!headed.group).then(|| self.origin(&headed.path));
            let reading = (member.as_ref().unwrap_or(&self.root), self.token.as_ref());
            crate::milestones::header(http, reading, (headed, glob), asked).await
        })
    }

    fn based<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        (repository, branch): (&'a str, &'a str),
        kept: Option<&'a herald_core::KeptBase>,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::BaseFound, Unpolled>> {
        Box::pin(async move {
            let origin = self.origin(repository);
            let reading = (&origin, self.token.as_ref());
            super::base::based(http, reading, branch, kept).await
        })
    }

    fn team_owner(&self) -> String {
        format!("{} {}", self.root.api(), self.owner)
    }

    fn teams<'a>(
        &'a self,
        http: &'a dyn DynHttp,
    ) -> herald_ports::Boxed<'a, Result<herald_kinds::Teamed, Unpolled>> {
        Box::pin(async move {
            let reading = (&self.root, self.token.as_ref());
            super::teams::teams(http, reading, &self.owner).await
        })
    }
}

/// The most of `open` pull requests one query over an owner's repositories
/// on `forge` lists: GitHub's search lists no more than [`SEARCHED`].
fn queried(forge: Forge, open: usize) -> usize {
    match forge {
        Forge::GitHub => open.min(SEARCHED),
        Forge::GitLab | Forge::Forgejo => open,
    }
}

/// What reading at most `most` open pull requests of an owner's
/// repositories on `forge` costs each round by one query over them,
/// `tokened` where its source reads with a token (ADR-0062).
#[must_use]
pub(crate) fn scope_cost(forge: Forge, tokened: bool, most: Most) -> herald_kinds::QueueCost {
    let read = ReadPath::of(forge, tokened);
    let path = match forge {
        Forge::GitHub => "search",
        Forge::GitLab => "group listing",
        Forge::Forgejo => "issue search",
    };
    let open = queried(forge, most.open);
    let bounded = Most {
        open,
        pulls: most.pulls,
    };
    let pages = open.div_ceil(PAGE);
    let completing = match read {
        ReadPath::Listing => 0,
        ReadPath::Graphql => open.div_ceil(PAGE),
        ReadPath::Detailed => most.pulls.min(open) * (PER_PULL + 1),
    };
    herald_kinds::QueueCost {
        path,
        requests: pages + completing,
        detailed: read == ReadPath::Detailed,
        mergeability: !matches!((forge, read), (Forge::GitHub, ReadPath::Detailed)),
        scoped: true,
        files: super::files_cost(read, bounded),
        renames: super::renames_cost(read, bounded),
        queue: super::queue_read(forge, tokened, open),
    }
}

#[cfg(test)]
mod tests;
