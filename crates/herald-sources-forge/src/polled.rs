//! One repository polled for each signal its source announces of it: its
//! releases, its tags, its packages' versions, or several, each asked with
//! its own validators (ADR-0031, ADR-0035).

use herald_core::status::NOT_FOUND;
use herald_core::{Address, Cursor, Event, Identity, Missing, Polled, Signal, Validators};
use herald_kinds::{Poll, Unpolled};
use herald_ports::{Answering as _, Boxed};
use lunarlight_http::{DynHttp, Response};

use crate::alerts;
use crate::described::{Described, Released};
use crate::forge::{Repository, validators};
use crate::graphed::Graphed;
use crate::issues;
use crate::kind::{originated, projected};
use crate::milestones;
use crate::options::{AlertChoice, IssueChoice, MilestoneChoice, PullChoice, RunChoice};
use crate::packages::{Asking, PackageList, Packaging, merged, packaged_of};
use crate::paging::{Before, Further, Held, back};
use crate::pulls;
use crate::runs;
use crate::tags::Listed;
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

/// The tags of the repository `id` on `host` that `cursor` has seen, by
/// name.
fn tags_seen(cursor: &Cursor, (host, id): (&str, u64)) -> Vec<String> {
    let repository = crate::wire::identity(host, id, "");
    cursor
        .seen
        .iter()
        .filter_map(|seen| seen.as_str().strip_prefix(repository.as_str()))
        .map(ToOwned::to_owned)
        .collect()
}

/// Whether `answer`, where one was asked, says something changed.
fn changed(answer: Option<&Response>) -> bool {
    answer.is_some_and(|answer| !Forge::unchanged(answer))
}

impl Releases {
    async fn ask(
        &self,
        http: &(dyn DynHttp + '_),
        request: lunarlight_http::Request,
    ) -> Result<Response, Unpolled> {
        http.answer(request).await.map_err(Unpolled::unreachable)
    }

    /// The tag `listed`, read in full through `http` where its listing
    /// names it alone.
    async fn read(&self, http: &(dyn DynHttp + '_), listed: Listed) -> Result<ForgeTag, Unpolled> {
        let name = match listed {
            Listed::Read(tag) => return Ok(tag),
            Listed::Named(name) => name,
        };
        let asked = self.origin.tag(&name, self.token.as_ref());
        let what = self.origin.forge().api().tag;
        Ok(crate::asked::found(http, what, asked).await?.into())
    }

    /// How its tags are first asked, the cursor's validators `kept` sent
    /// where the forge lists them newest first: GitLab by `order_by =
    /// updated`, Forgejo by when each was made; through GraphQL on GitHub
    /// with a token, the newest tagged commit first; and on GitHub without
    /// one by name, read whole, with no validators (ADR-0128).
    async fn tags_asked(
        &self,
        http: &(dyn DynHttp + '_),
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
        let url = request.url.expose().to_string();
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
        http: &(dyn DynHttp + '_),
        (repository, tags): (&Repository, Tags),
        (released, cursor): (&[Event], Option<&Cursor>),
    ) -> Result<Tagged, Unpolled> {
        let forge = self.origin.forge();
        let page = repository.page.as_deref().unwrap_or_default();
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
                    api: self.origin.api(),
                    endpoint: &endpoint,
                    token,
                    path: self.origin.path(),
                    page: self.origin.reading().page,
                    pages: self.origin.reading().pages,
                    parse,
                };
                let names = cursor
                    .filter(|_| read_before)
                    .map(|cursor| tags_seen(cursor, (&host, repository.id)));
                graphed.tags(http, names).await?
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
    let forge = origin.forge();
    let Described {
        repository, origin, ..
    } = origin.described(http, token).await?;
    let page = repository.page.as_deref().unwrap_or_default();
    let url = forge.tag_page(page, tag);
    let read = releases.read(&http, Listed::Named(tag.to_owned())).await?;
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
        http: &(dyn DynHttp + '_),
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
        http: &(dyn DynHttp + '_),
        (cursor, now): (Option<&Cursor>, jiff::Timestamp),
    ) -> Result<Option<Polled>, Unpolled> {
        let token = self.token.as_ref();
        let releases = if self.signals.takes(Signal::Release) {
            Some(self.origin.releases(http, token, cursor).await?)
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
        let asked = releases.as_ref().is_some_and(Released::changed)
            || tags.as_ref().is_some_and(Tags::changed)
            || listed.changed();
        if !asked && (!asks_packages || matches!(self.list, PackageList::Kept)) {
            return Ok(None);
        }
        let described = self
            .origin
            .described(http, token)
            .await
            .map_err(|unpolled| self.unread(unpolled))?;
        let forge = self.origin.forge();
        let repository = &described.repository;
        let packaged = if asks_packages {
            let asking = Asking {
                origin: &self.origin,
                token,
                packaging: &self.packaging,
                rule: self.signals.prerelease,
                list: &self.list,
                repository: self.visibility,
            };
            Some(packaged_of(http, &asking, &described, (cursor, now)).await?)
        } else {
            None
        };
        if !asked && !packaged.as_ref().is_some_and(|packaged| packaged.changed) {
            return Ok(None);
        }
        let mut polled = releases
            .map(|read| read.polled(forge, repository, self.signals.prerelease))
            .transpose()
            .map_err(Unpolled::unread)?
            .unwrap_or_default();
        if let Some(tags) = tags {
            let validators = tag_validators(&tags, kept);
            if tags.changed() {
                let tagged = self
                    .tagged(http, (repository, tags), (&polled.events, cursor))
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
        let mut polled = listed.merged(polled, repository)?;
        polled
            .events
            .sort_by_key(|event| std::cmp::Reverse(event.occurred()));
        polled.watched = self.watched;
        let polled = crate::first::signalled(polled, cursor, &self.signals);
        projected(originated(polled, &described.origin), self.project.clone()).map(Some)
    }

    /// Why a read of its repository stopped as `unpolled` says: nothing yet,
    /// where its source waits for a repository the forge answered as not
    /// found (ADR-0129).
    fn unread(&self, unpolled: Unpolled) -> Unpolled {
        match unpolled {
            Unpolled::Answered {
                status: NOT_FOUND, ..
            } if self.missing == Missing::Wait => Unpolled::Missing(format!(
                "{} was not found",
                self.origin.forge().api().repository
            )),
            unpolled => unpolled,
        }
    }

    /// Why it reads nothing yet, its repository asked through `http`, where
    /// its source waits for it and the forge answers it as not found.
    async fn awaiting(&self, http: &(dyn DynHttp + '_)) -> Option<String> {
        if self.missing != Missing::Wait {
            return None;
        }
        let described = self.origin.described(http, self.token.as_ref()).await;
        match self.unread(described.err()?) {
            Unpolled::Missing(why) => Some(why),
            _ => None,
        }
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
        Box::pin(async move { self.awaiting(&http).await })
    }
}

#[cfg(test)]
mod tests;
