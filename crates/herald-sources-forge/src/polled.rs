//! One repository polled for each signal its source announces of it: its
//! releases, its tags, its packages' versions, or several, each asked with
//! its own validators (ADR-0031, ADR-0035).

use herald_core::status::NOT_FOUND;
use herald_core::{Address, Cursor, Event, Identity, Missing, Polled, Signal, Validators};
use herald_kinds::{Poll, Unpolled};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, Response};
use herald_wire::SourceError;

use crate::alerts;
use crate::forge::{Repository, validators};
use crate::graphed::Graphed;
use crate::issues;
use crate::kind::{originated, projected};
use crate::milestones;
use crate::options::{AlertChoice, IssueChoice, MilestoneChoice, PullChoice, RunChoice};
use crate::packages::{Asking, PackageList, Packaging, merged, packaged_of};
use crate::paging::{Back, Before, Further, Held, Stamp, back, once};
use crate::pulls;
use crate::runs;
use crate::tags::{Listed, Pointed};
use crate::wire::{ForgeTag, tag_event};
use crate::{Forge, Origin, Signals, Token};

/// A repository's releases, tags and package versions, as its source's
/// signals ask, polled with the token the config names, and announced as
/// of the project a template named, where one did; who may see it, where
/// its owner's listing said; and what a poll makes of the repository
/// answered as not found (ADR-0129).
#[derive(Debug)]
pub(crate) struct Releases {
    pub(crate) origin: Origin,
    pub(crate) token: Option<Token>,
    pub(crate) project: Option<Result<String, String>>,
    pub(crate) signals: Signals,
    pub(crate) backfill: usize,
    pub(crate) held: Option<jiff::SignedDuration>,
    pub(crate) watched: usize,
    pub(crate) packaging: Packaging,
    pub(crate) list: PackageList,
    pub(crate) visibility: Option<herald_core::Visibility>,
    pub(crate) runs: RunChoice,
    pub(crate) alerts: AlertChoice,
    pub(crate) pulls: PullChoice,
    pub(crate) issues: IssueChoice,
    pub(crate) milestones: MilestoneChoice,
    pub(crate) missing: Missing,
    /// GitHub's GraphQL endpoint its tags are listed through, where it has
    /// a token (ADR-0128).
    pub(crate) graphql: Option<String>,
}

/// How a poll lists a repository's tags (ADR-0128).
enum Tags {
    /// Through the forge's REST API, the first page answered at its URL,
    /// newest first where `dated` says so and by name otherwise.
    Listed {
        answer: Response,
        url: String,
        dated: bool,
    },
    /// Through GitHub's GraphQL API at this endpoint, the newest tagged
    /// commit first.
    Graphed(String),
}

impl Tags {
    /// Whether they may have changed since the poll before: a listing by
    /// name, read whole and asked with no validators, and one through
    /// GraphQL always may.
    fn changed(&self) -> bool {
        match self {
            Self::Listed { answer, .. } => changed(Some(answer)),
            Self::Graphed(_) => true,
        }
    }
}

/// The validators a poll of a repository's tags keeps of `tags`, the
/// cursor's `kept` where a listing newest first answered that nothing
/// changed, and none for a listing by name or through GraphQL, which asks
/// with none.
fn tag_validators(tags: &Tags, kept: Option<&Validators>) -> Validators {
    match tags {
        Tags::Listed {
            answer,
            dated: true,
            ..
        } if changed(Some(answer)) => validators(answer),
        Tags::Listed { dated: true, .. } => kept.cloned().unwrap_or_default(),
        Tags::Listed { .. } | Tags::Graphed(_) => Validators::default(),
    }
}

/// What a poll asked of a repository's runs and alerts, with the
/// answers.
struct Signalled<'a> {
    runs: Option<(runs::Asking<'a>, runs::Asked)>,
    alerts: Option<(alerts::Asking<'a>, alerts::Asked)>,
    pulls: Option<(pulls::Asking<'a>, pulls::Asked)>,
    issues: Option<(issues::Asking<'a>, issues::Asked)>,
    milestones: Option<(milestones::Asking<'a>, milestones::Followed)>,
}

impl Signalled<'_> {
    /// Whether some listing changed since it was last read.
    fn changed(&self) -> bool {
        self.runs.as_ref().is_some_and(|(_, asked)| asked.changed())
            || self
                .alerts
                .as_ref()
                .is_some_and(|(_, asked)| asked.changed())
            || self
                .pulls
                .as_ref()
                .is_some_and(|(_, asked)| asked.changed())
            || self
                .issues
                .as_ref()
                .is_some_and(|(_, asked)| asked.changed())
            || self
                .milestones
                .as_ref()
                .is_some_and(|(_, followed)| followed.changed)
    }

    /// `polled` with the runs and alerts of `repository` its listings
    /// found.
    fn merged(self, mut polled: Polled, repository: &Repository) -> Result<Polled, Unpolled> {
        if let Some((asking, asked)) = self.runs {
            polled = runs::merged(polled, asking.read(&asked, repository)?);
        }
        if let Some((asking, asked)) = self.alerts {
            polled = runs::merged(polled, asking.read(&asked, repository)?);
        }
        if let Some((asking, asked)) = self.pulls {
            polled = runs::merged(polled, asking.read(&asked, repository)?);
        }
        if let Some((asking, asked)) = self.issues {
            polled = runs::merged(polled, asking.read(&asked, repository)?);
        }
        if let Some((asking, followed)) = self.milestones {
            polled = runs::merged(polled, asking.read(followed, repository)?);
        }
        Ok(polled)
    }
}

/// What the tags answer of a poll found: the events of tags read in full,
/// the identities of those only remembered, those listed that the cursor
/// had seen, kept seen as tags are told by name alone, and whether their
/// listing was
/// read back to the most pages a poll reads before it reached a tag seen
/// (ADR-0128).
struct Tagged {
    events: Vec<Event>,
    passed: Vec<Identity>,
    listed: Vec<Identity>,
    cut: bool,
}

/// The name a poll keeps how far the releases listing reached under.
const RELEASES: &str = "release";

/// When the newest item the listing `name` listed when `cursor` last read
/// it was made or last changed, where it keeps that.
fn reached(cursor: Option<&Cursor>, name: &str) -> Option<jiff::Timestamp> {
    cursor.and_then(|cursor| cursor.reached.get(name).copied())
}

/// Whether `answer`, where one was asked, says something changed.
fn changed(answer: Option<&Response>) -> bool {
    answer.is_some_and(|answer| !Forge::unchanged(answer))
}

impl Releases {
    async fn ask(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        request: herald_ports::Request,
    ) -> Result<Response, Unpolled> {
        http.send(request).await.map_err(Unpolled::unreachable)
    }

    /// The tag `listed`, read in full through `http` where its listing
    /// leaves something out.
    async fn read(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        listed: Listed,
    ) -> Result<ForgeTag, Unpolled> {
        let (forge, token) = (self.origin.forge(), self.token.as_ref());
        let read = match listed {
            Listed::Read(tag) => return Ok(tag),
            Listed::Referenced(name) => {
                let reference = self
                    .ask(http, self.origin.reference_request(&name, token)?)
                    .await?;
                match forge.pointed(&reference).map_err(Unpolled::unread)? {
                    Pointed::Tag(sha) => {
                        let object = self
                            .ask(http, self.origin.tag_object_request(&sha, token)?)
                            .await?;
                        forge
                            .tag_object(&object, None)
                            .map(|tag| ForgeTag { name, ..tag })
                    }
                    Pointed::Commit(sha) => {
                        let commit = self
                            .ask(http, self.origin.commit_request(&sha, token)?)
                            .await?;
                        forge.committed(&commit, &name)
                    }
                }
            }
            Listed::Annotated {
                name,
                object,
                message,
            } => {
                let object = self
                    .ask(http, self.origin.tag_object_request(&object, token)?)
                    .await?;
                forge
                    .tag_object(&object, message)
                    .map(|tag| ForgeTag { name, ..tag })
            }
        };
        read.map_err(Unpolled::unread)
    }

    /// The releases listing whose first page is `first`, the answer to the
    /// page asked for at its URL, read back as far as `cursor` says, each
    /// release dated by when it was published, or else made, as GitHub and
    /// Forgejo date one, or on GitLab released (ADR-0128): GitHub dates a
    /// release made of an older commit by that commit, so one published
    /// since the poll before but made before it would read as one it had
    /// read.
    async fn releases_back(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        first: (Response, String),
        cursor: Option<&Cursor>,
    ) -> Result<Back, Unpolled> {
        let forge = self.origin.forge();
        let token = self.token.as_ref();
        let since = reached(cursor, RELEASES);
        let parse = self.origin.reading().parse;
        let stamp = match forge {
            Forge::GitLab => Stamp::listed("released_at"),
            Forge::GitHub | Forge::Forgejo => Stamp::listed("published_at").or("created_at"),
        };
        let path = self.origin.releases_path();
        let numbered = |number: usize| self.origin.get(&format!("{path}&page={number}"), token);
        let held = |page: &Response| Held::dated((stamp, parse), &page.body);
        let further = Further::of(&self.origin, token, forge.api().releases);
        back(
            http,
            further,
            (first, Before::Dated(since)),
            &numbered,
            &held,
        )
        .await
    }

    /// The releases of `repository` the pages `read` list, newest first,
    /// with the validators of the first, how far they reached past what
    /// `cursor` keeps, and whether they were cut (ADR-0128).
    fn released(
        &self,
        repository: &Repository,
        read: &Back,
        cursor: Option<&Cursor>,
    ) -> Result<Polled, Unpolled> {
        let forge = self.origin.forge();
        let reading = (self.origin.reading().parse, self.signals.prerelease);
        let mut polled = forge
            .releases(repository, read.first(), reading)
            .map_err(Unpolled::unread)?;
        for page in read.later() {
            let more = forge
                .releases(repository, page, reading)
                .map_err(Unpolled::unread)?;
            polled.events.extend(more.events);
        }
        polled.events = once(polled.events);
        if let Some(newest) = read.newest.max(reached(cursor, RELEASES)) {
            polled.reached.insert(RELEASES.to_owned(), newest);
        }
        polled.cut = read.cut;
        Ok(polled)
    }

    /// How its tags are first asked, the cursor's validators `kept` sent
    /// where the forge lists them newest first: GitLab by `order_by =
    /// updated`, Forgejo by when each was made; through GraphQL on GitHub
    /// with a token, the newest tagged commit first; and on GitHub without
    /// one by name, read whole, with no validators (ADR-0128).
    async fn tags_asked(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        kept: Option<&Validators>,
    ) -> Result<Tags, Unpolled> {
        let forge = self.origin.forge();
        if let Some(endpoint) = self.graphql.as_ref().filter(|_| forge == Forge::GitHub) {
            return Ok(Tags::Graphed(endpoint.clone()));
        }
        let dated = forge != Forge::GitHub;
        let request = self
            .origin
            .tags_request(kept.filter(|_| dated), self.token.as_ref())?;
        let url = request.url.expose();
        Ok(Tags::Listed {
            answer: self.ask(http, request).await?,
            url,
            dated,
        })
    }

    /// The tags of `repository` that no release in `released` shares an
    /// identity with and `cursor` has not seen, listed as `tags` says
    /// (ADR-0128): newest first, read back while a page holds no tag
    /// `cursor` has seen where it read the listing before, or by name,
    /// read whole; each read in full where the source has a cursor, and
    /// with none only the newest `backfill`, the rest remembered without
    /// being read.
    async fn tagged(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        (repository, tags): (&Repository, Tags),
        (released, cursor): (&[Event], Option<&Cursor>),
    ) -> Result<Tagged, Unpolled> {
        let forge = self.origin.forge();
        let page = repository.page.as_deref().ok_or_else(|| {
            Unpolled::Unreadable(format!(
                "{} names no web page of the repository",
                forge.api().repository
            ))
        })?;
        let host = Address::parse(page)
            .ok_or_else(|| {
                Unpolled::Unreadable(format!("the repository's page {page} names no host"))
            })?
            .host()
            .to_owned();
        let (token, parse) = (self.token.as_ref(), self.origin.reading().parse);
        let seen = |name: &str| {
            let identity = crate::wire::identity(&host, repository.id, name);
            cursor.is_some_and(|cursor| cursor.seen.contains(&identity))
        };
        let read_before = cursor.is_some_and(|cursor| cursor.validators(Signal::Tag).is_some());
        let (listed, cut) = match tags {
            Tags::Graphed(endpoint) => {
                let graphed = Graphed {
                    endpoint: &endpoint,
                    token,
                    path: self.origin.path(),
                    page: self.origin.reading().page,
                    pages: self.origin.reading().pages,
                    parse,
                };
                let (names, cut) = graphed.names(http, (read_before, &seen)).await?;
                (names.into_iter().map(Listed::Referenced).collect(), cut)
            }
            Tags::Listed { answer, url, dated } => {
                let path = self.origin.tags_path();
                let numbered =
                    |number: usize| self.origin.get(&format!("{path}&page={number}"), token);
                let held = |page: &Response| {
                    let listed = forge.tags(page, parse).ok()?;
                    Some(Held::named(
                        listed.iter().map(|entry| entry.name().to_owned()),
                    ))
                };
                let before = if dated {
                    Before::Named {
                        read: read_before,
                        seen: &seen,
                    }
                } else {
                    Before::Every
                };
                let further = Further::of(&self.origin, token, forge.api().tags);
                let read = back(http, further, ((answer, url), before), &numbered, &held).await?;
                let mut listed: Vec<Listed> = Vec::new();
                for page in read.pages() {
                    for entry in forge.tags(page, parse).map_err(Unpolled::unread)? {
                        if !listed.iter().any(|kept| kept.name() == entry.name()) {
                            listed.push(entry);
                        }
                    }
                }
                (listed, read.cut)
            }
        };
        let mut tagged = Tagged {
            events: Vec::new(),
            passed: Vec::new(),
            listed: Vec::new(),
            cut,
        };
        for entry in listed {
            let identity = crate::wire::identity(&host, repository.id, entry.name());
            if released.iter().any(|event| event.identity() == &identity) {
                continue;
            }
            if seen(entry.name()) {
                tagged.listed.push(identity);
                continue;
            }
            if cursor.is_none() && tagged.events.len() >= self.backfill {
                tagged.passed.push(identity);
                continue;
            }
            let url = forge.tag_page(page, entry.name());
            let tag = self.read(http, entry).await?;
            let event = tag_event(
                forge.api().tags,
                repository,
                (tag, url),
                self.signals.prerelease,
            )
            .map_err(Unpolled::unreadable)?;
            tagged.events.push(event);
        }
        Ok(tagged)
    }
}

/// The event of the tag `tag` of the repository `origin` names, read in
/// full through `http` with `token`, its pre-release told by `rule`: what a
/// CI run for a tag announces (ADR-0032).
///
/// # Errors
///
/// Where the forge cannot be reached, or its answers cannot be read.
pub async fn tag_event_of(
    origin: &Origin,
    http: &dyn DynHttp,
    (tag, token): (&str, Option<&Token>),
    rule: herald_core::PrereleaseRule,
) -> Result<Event, Unpolled> {
    let releases = Releases {
        origin: origin.clone(),
        token: token.cloned(),
        project: None,
        signals: Signals {
            taken: [Signal::Tag].into(),
            prerelease: rule,
        },
        backfill: 0,
        held: None,
        watched: 0,
        packaging: Packaging::of(origin.forge(), &crate::SourceOptions::default()),
        list: PackageList::Own,
        visibility: None,
        runs: RunChoice::default(),
        alerts: crate::SourceOptions::default().alert_choice(origin.forge()),
        pulls: crate::SourceOptions::default().pull_choice(),
        issues: crate::SourceOptions::default().issue_choice(),
        milestones: crate::SourceOptions::default().milestone_choice(),
        missing: Missing::Fail,
        graphql: None,
    };
    let http = Erased(http);
    let forge = origin.forge();
    let described = releases
        .ask(&http, origin.repository_request(token)?)
        .await?;
    let repository = forge.repository(&described).map_err(Unpolled::unread)?;
    let listed = match forge {
        Forge::GitHub => Listed::Referenced(tag.to_owned()),
        Forge::GitLab | Forge::Forgejo => {
            let answer = releases.ask(&http, origin.tag_request(tag, token)?).await?;
            forge.tag(tag, &answer).map_err(Unpolled::unread)?
        }
    };
    let page = repository.page.as_deref().ok_or_else(|| {
        Unpolled::Unreadable(format!(
            "{} names no web page of the repository",
            forge.api().repository
        ))
    })?;
    let origin = origin.described(&described).map_err(Unpolled::unreadable)?;
    let url = forge.tag_page(page, tag);
    let read = releases.read(&http, listed).await?;
    tag_event(forge.api().tags, &repository, (read, url), rule)
        .map(|event| event.from_origin(origin))
        .map_err(Unpolled::unreadable)
}

impl Releases {
    /// How its repository's runs are asked, where its signals take them.
    fn run_asking(&self) -> Option<runs::Asking<'_>> {
        self.signals.takes(Signal::Run).then_some(runs::Asking {
            origin: &self.origin,
            token: self.token.as_ref(),
            choice: &self.runs,
        })
    }

    /// What a poll at `now` since `cursor` asks through `http` of its
    /// repository's runs, alerts, pull requests, issues and milestones,
    /// where its signals take them.
    async fn listed<'a>(
        &'a self,
        http: &Erased<'_, dyn DynHttp + '_>,
        (cursor, now): (Option<&Cursor>, jiff::Timestamp),
    ) -> Result<Signalled<'a>, Unpolled> {
        let runs = match self.run_asking() {
            Some(asking) => {
                let asked = asking.asked(http, cursor).await?;
                Some((asking, asked))
            }
            None => None,
        };
        let alerts = match self.alert_asking() {
            Some(asking) => {
                let asked = asking.asked(http, cursor).await?;
                Some((asking, asked))
            }
            None => None,
        };
        let pulls = match self.pull_asking() {
            Some(asking) => {
                let asked = asking.asked(http, cursor).await?;
                Some((asking, asked))
            }
            None => None,
        };
        let issues = match self.issue_asking() {
            Some(asking) => {
                let asked = asking.asked(http, cursor).await?;
                Some((asking, asked))
            }
            None => None,
        };
        let milestones = match self.milestone_asking() {
            Some(asking) => {
                let followed = asking.asked(http, cursor, now).await?;
                Some((asking, followed))
            }
            None => None,
        };
        Ok(Signalled {
            runs,
            alerts,
            pulls,
            issues,
            milestones,
        })
    }

    /// How its repository's pull requests are asked, where its signals
    /// take them.
    fn pull_asking(&self) -> Option<pulls::Asking<'_>> {
        self.signals
            .takes(Signal::PullRequest)
            .then_some(pulls::Asking {
                origin: &self.origin,
                token: self.token.as_ref(),
                choice: &self.pulls,
            })
    }

    /// How its repository's issues are asked, where its signals take them.
    fn issue_asking(&self) -> Option<issues::Asking<'_>> {
        self.signals.takes(Signal::Issue).then_some(issues::Asking {
            origin: &self.origin,
            token: self.token.as_ref(),
            choice: &self.issues,
        })
    }

    /// How its repository's milestones are asked, where its signals take
    /// them.
    fn milestone_asking(&self) -> Option<milestones::Asking<'_>> {
        self.signals
            .takes(Signal::Milestone)
            .then_some(milestones::Asking {
                origin: &self.origin,
                token: self.token.as_ref(),
                choice: &self.milestones,
            })
    }

    /// How its repository's alerts are asked, where its signals take them.
    fn alert_asking(&self) -> Option<alerts::Asking<'_>> {
        self.signals.takes(Signal::Alert).then_some(alerts::Asking {
            origin: &self.origin,
            token: self.token.as_ref(),
            choice: &self.alerts,
        })
    }
}

impl Releases {
    /// What a poll at `now` since `cursor` finds through `http`, or nothing
    /// where nothing changed.
    async fn found(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        (cursor, now): (Option<&Cursor>, jiff::Timestamp),
    ) -> Result<Option<Polled>, Unpolled> {
        let token = self.token.as_ref();
        let releases = if self.signals.takes(Signal::Release) {
            let request = self.origin.releases_request(cursor, token)?;
            let url = request.url.expose();
            let first = self.ask(http, request).await?;
            Some(self.releases_back(http, (first, url), cursor).await?)
        } else {
            None
        };
        let kept = cursor.and_then(|cursor| cursor.validators(Signal::Tag));
        let tags = if self.signals.takes(Signal::Tag) {
            Some(self.tags_asked(http, kept).await?)
        } else {
            None
        };
        let listed = self.listed(http, (cursor, now)).await?;
        let asks_packages = self.signals.takes(Signal::Package);
        let asked = releases.as_ref().is_some_and(Back::changed)
            || tags.as_ref().is_some_and(Tags::changed)
            || listed.changed();
        if !asked && (!asks_packages || matches!(self.list, PackageList::Kept)) {
            return Ok(None);
        }
        let described = self
            .ask(http, self.origin.repository_request(token)?)
            .await?;
        let forge = self.origin.forge();
        let repository = forge
            .repository(&described)
            .map_err(|error| self.unread(&described, error))?;
        let origin = self
            .origin
            .described(&described)
            .map_err(Unpolled::unreadable)?;
        let packaged = if asks_packages {
            let asking = Asking {
                origin: &self.origin,
                token,
                packaging: &self.packaging,
                rule: self.signals.prerelease,
                list: &self.list,
                repository: self.visibility,
            };
            Some(packaged_of(http, &asking, (&repository, &described), (cursor, now)).await?)
        } else {
            None
        };
        if !asked && !packaged.as_ref().is_some_and(|packaged| packaged.changed) {
            return Ok(None);
        }
        let mut polled = match &releases {
            Some(read) if read.changed() => self.released(&repository, read, cursor)?,
            Some(_) => Polled {
                etag: cursor.and_then(|cursor| cursor.etag.clone()),
                last_modified: cursor.and_then(|cursor| cursor.last_modified.clone()),
                reached: reached(cursor, RELEASES)
                    .map(|reached| (RELEASES.to_owned(), reached))
                    .into_iter()
                    .collect(),
                ..Polled::default()
            },
            None => Polled::default(),
        };
        if let Some(tags) = tags {
            let validators = tag_validators(&tags, kept);
            if tags.changed() {
                let tagged = self
                    .tagged(http, (&repository, tags), (&polled.events, cursor))
                    .await?;
                polled.events.extend(tagged.events);
                polled.passed = tagged.passed;
                polled.listed.extend(tagged.listed);
                polled.cut |= tagged.cut;
            }
            polled.signals.insert(Signal::Tag, validators);
        }
        let polled = match packaged {
            Some(packaged) => merged(Some(polled), packaged, cursor).unwrap_or_default(),
            None => polled,
        };
        let mut polled = listed.merged(polled, &repository)?;
        polled
            .events
            .sort_by_key(|event| std::cmp::Reverse(event.occurred()));
        polled.watched = self.watched;
        let polled = crate::first::signalled(polled, cursor, &self.signals);
        projected(originated(polled, &origin), self.project.clone()).map(Some)
    }

    /// Why a read of its repository answered with `described` stops on
    /// `error`: nothing yet, where its source waits for a repository the
    /// forge answered as not found (ADR-0129).
    fn unread(&self, described: &Response, error: SourceError) -> Unpolled {
        self.missing_of(described)
            .map_or_else(|| Unpolled::unread(error), Unpolled::Missing)
    }

    /// Why it reads nothing yet, where its source waits for its repository
    /// and `described`, the forge's answer to the repository, says it is
    /// not found.
    fn missing_of(&self, described: &Response) -> Option<String> {
        (self.missing == Missing::Wait && described.status == NOT_FOUND)
            .then(|| format!("{} was not found", self.origin.forge().api().repository))
    }

    /// Why it reads nothing yet, its repository asked through `http`, where
    /// its source waits for it and the forge answers it as not found.
    async fn awaiting(&self, http: &Erased<'_, dyn DynHttp + '_>) -> Option<String> {
        if self.missing != Missing::Wait {
            return None;
        }
        let request = self.origin.repository_request(self.token.as_ref()).ok()?;
        let described = self.ask(http, request).await.ok()?;
        self.missing_of(&described)
    }
}

impl Poll for Releases {
    fn api(&self) -> &str {
        self.origin.api()
    }

    fn bases(&self) -> &[String] {
        self.packaging.bases()
    }

    fn remembered(&self) -> usize {
        self.origin.reading().remembered
    }

    fn tag_window(&self) -> Option<jiff::SignedDuration> {
        self.held
    }

    fn polled<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        cursor: Option<&'a Cursor>,
        now: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<Polled>, Unpolled>> {
        Box::pin(async move {
            let http = Erased(http);
            match Box::pin(self.found(&http, (cursor, now))).await {
                Err(unpolled @ Unpolled::Answered { .. }) => Err(self
                    .awaiting(&http)
                    .await
                    .map_or(unpolled, Unpolled::Missing)),
                found => found,
            }
        })
    }

    fn awaited<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Option<String>> {
        Box::pin(async move {
            let http = Erased(http);
            self.awaiting(&http).await
        })
    }
}

#[cfg(test)]
mod tests;
