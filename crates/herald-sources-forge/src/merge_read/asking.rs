//! How a merge queue's reads ask its forge: through Lunarlight's client
//! with the source's read credential, each refusal naming what that
//! credential must hold, and the reads every forge answers alike
//! (ADR-0149).

use std::collections::BTreeSet;

use herald_kinds::Unpolled;
use herald_ports::{Answered as _, Answering as _};
use lunarlight_forge::{
    Error, Flow, Kind, Limits, Listed, On, PullRequest, Repository, State, Which, page_of, run,
};
use lunarlight_http::{DynHttp, Request, Response, Step, status};
use serde::de::DeserializeOwned;

use super::{ForgeMergeReader, Mark, Opened, Review, Reviews, Said, label_actor, scopes};
use crate::Forge;
use crate::asked::{at, polled, unasked};
use crate::limited::{checked, limited};

/// The most of any one listing a read takes: pull requests, comments,
/// label events, pushes, reviews, checks or files.
pub(super) const MOST_LISTED: usize = 500;

/// What a pull request read on its own is called in an error.
pub(super) const PULL: &str = "the pull request";

/// What a pull request's head is called in an error.
const HEAD: &str = "head of the pull request";

/// What a listing of open pull requests is called in an error.
const OPENED: &str = "open pull requests";

/// The review state that approves, as GitHub and Forgejo name it.
const APPROVED: &str = "APPROVED";

/// That the forge has no `what`, or shows none.
fn unfound(what: &str) -> Unpolled {
    Unpolled::Unreadable(format!("the forge found no {what}"))
}

/// `said`, which the forge must say of `what`.
pub(super) fn there<T>(said: Option<T>, what: &str) -> Result<T, Unpolled> {
    said.ok_or_else(|| unfound(what))
}

/// A flow that only reads, so each request of it is said to be sent again
/// where it failed in a way that may pass (ADR-0125), with whether an answer
/// after its first said nothing is there, which Lunarlight reads as an empty
/// listing.
struct Reading<F> {
    flow: F,
    begun: bool,
    gone: bool,
}

impl<F> Reading<F> {
    /// `flow`, none of it answered.
    const fn of(flow: F) -> Self {
        Self {
            flow,
            begun: false,
            gone: false,
        }
    }
}

impl<F: Flow> Flow for Reading<F> {
    type Output = (F::Output, bool);
    type Error = F::Error;

    fn start(&mut self) -> Request {
        self.begun = false;
        self.gone = false;
        self.flow.start().repeatable()
    }

    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Self::Error> {
        self.gone |= self.begun && response.status == status::NOT_FOUND;
        self.begun = true;
        Ok(match self.flow.answer(response)? {
            Step::Send(request) => Step::Send(request.repeatable()),
            Step::Done(found) => Step::Done((found, self.gone)),
        })
    }
}

impl Opened {
    /// `pull` with its head.
    ///
    /// # Errors
    ///
    /// Where the forge names no head of it.
    fn of(pull: PullRequest) -> Result<Self, Unpolled> {
        let head = there(pull.head_sha().map(ToOwned::to_owned), HEAD)?;
        Ok(Self { head, pull })
    }
}

impl ForgeMergeReader {
    /// The forge.
    pub(super) const fn forge(&self) -> Forge {
        self.origin.forge()
    }

    /// That the forge refused the read credential `what`.
    pub(super) fn refused(&self, what: &str) -> Unpolled {
        Unpolled::Unreadable(format!(
            "the forge refused {what}: a merge queue reads with {}",
            scopes(self.forge())
        ))
    }

    /// The repository, asked with the read credential through Lunarlight's
    /// client, a listing read no further than the pages of [`MOST_LISTED`].
    ///
    /// # Errors
    ///
    /// Where its path names nothing in a URL path (ADR-0067).
    pub(super) fn repository(&self) -> Result<Repository, Unpolled> {
        self.origin.checked()?;
        let forge = self.forge();
        let limits = Limits::new()
            .answer(self.origin.reading().parse)
            .items(usize::MAX)
            .pages(MOST_LISTED.div_ceil(page_of(forge.into())));
        let asked = at(forge, self.origin.api(), self.token.as_ref(), limits)
            .and_then(|api| api.graphql_at(&self.graphql))
            .and_then(|api| api.repository(self.origin.path()));
        polled("the repository", asked)
    }

    /// What the flow `asked` finds of `what` through `http`, with whether an
    /// answer after its first said nothing is there.
    async fn reading<F>(
        &self,
        http: &(dyn DynHttp + '_),
        what: &'static str,
        asked: Result<F, Error>,
    ) -> Result<(F::Output, bool), Unpolled>
    where
        F: Flow<Error = Error>,
    {
        run(Reading::of(polled(what, asked)?), http)
            .await
            .map_err(|error| match error.reason() {
                Kind::Unauthorized | Kind::Forbidden => self.refused(what),
                _ => unasked(what, &error).into(),
            })
    }

    /// What the flow `asked` finds of `what` through `http`.
    pub(super) async fn asked<F>(
        &self,
        http: &(dyn DynHttp + '_),
        what: &'static str,
        asked: Result<F, Error>,
    ) -> Result<F::Output, Unpolled>
    where
        F: Flow<Error = Error>,
    {
        Ok(self.reading(http, what, asked).await?.0)
    }

    /// What the flow `asked` finds of `what`, where it must be there.
    pub(super) async fn needed<F, T>(
        &self,
        http: &(dyn DynHttp + '_),
        what: &'static str,
        asked: Result<F, Error>,
    ) -> Result<T, Unpolled>
    where
        F: Flow<Error = Error, Output = Option<T>>,
    {
        there(self.asked(http, what, asked).await?, what)
    }

    /// What the flow `asked` finds of `what`, where it and everything the
    /// flow asks for after it, `later`, must be there.
    pub(super) async fn throughout<F, T>(
        &self,
        http: &(dyn DynHttp + '_),
        (what, later): (&'static str, &'static str),
        asked: Result<F, Error>,
    ) -> Result<T, Unpolled>
    where
        F: Flow<Error = Error, Output = Option<T>>,
    {
        let (found, gone) = self.reading(http, what, asked).await?;
        if gone {
            return Err(unfound(later));
        }
        there(found, what)
    }

    /// The listing `asked` reads of `what`, one that is not there refused
    /// as one the credential may not read.
    pub(super) async fn listed<F, T>(
        &self,
        http: &(dyn DynHttp + '_),
        what: &'static str,
        asked: Result<F, Error>,
    ) -> Result<Listed<T>, Unpolled>
    where
        F: Flow<Error = Error, Output = Option<Listed<T>>>,
    {
        self.asked(http, what, asked)
            .await?
            .ok_or_else(|| self.refused(what))
    }

    /// The answer to `request`, sent through `http`, read as `what`; none
    /// where the forge says nothing is there.
    pub(super) async fn read<T: DeserializeOwned>(
        &self,
        http: &(dyn DynHttp + '_),
        request: Request,
        what: &'static str,
    ) -> Result<Option<T>, Unpolled> {
        let forge = self.forge();
        let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
        if let Some(limited) = limited(forge, what, &answer) {
            return Err(limited);
        }
        match answer.status {
            status::NOT_FOUND => return Ok(None),
            status::UNAUTHORIZED | status::FORBIDDEN => return Err(self.refused(what)),
            _ => {}
        }
        checked(forge, what, &answer)?;
        herald_wire::read(what, self.origin.reading().parse, answer.whole())
            .map(Some)
            .map_err(Unpolled::unreadable)
    }

    /// Each open pull request into `branch`, the last changed first.
    ///
    /// # Errors
    ///
    /// Where the forge refuses it, or it holds more than [`MOST_LISTED`],
    /// so a gesture past them would go unseen.
    pub(super) async fn opened(
        &self,
        http: &(dyn DynHttp + '_),
        branch: &str,
    ) -> Result<Vec<Opened>, Unpolled> {
        let asked = self.repository()?.pulls_into(Which::Open, branch);
        let listed = self.listed(http, OPENED, asked).await?;
        if !listed.whole() {
            return Err(Unpolled::Unreadable(format!(
                "more than {MOST_LISTED} pull requests are open, and herald reads no more"
            )));
        }
        let mut seen = BTreeSet::new();
        listed
            .into_items()
            .into_iter()
            .filter(|pull| seen.insert(pull.number()))
            .map(Opened::of)
            .collect()
    }

    /// The pull request `number`, where it is open into `branch`.
    pub(super) async fn opened_one(
        &self,
        http: &(dyn DynHttp + '_),
        (branch, number): (&str, u64),
    ) -> Result<Option<Opened>, Unpolled> {
        let asked = self.repository()?.pull(number);
        self.asked(http, PULL, asked)
            .await?
            .filter(|pull| {
                pull.state() == State::Open && !pull.locked() && pull.base() == Some(branch)
            })
            .map(Opened::of)
            .transpose()
    }

    /// The label `label` added to and removed from pull request `number`,
    /// each by the account the forge records, with whether its events were
    /// read whole.
    pub(super) async fn labelled(
        &self,
        http: &(dyn DynHttp + '_),
        number: u64,
        label: &str,
    ) -> Result<(Vec<Mark>, bool), Unpolled> {
        let asked = self.repository()?.label_events(On::Pull(number));
        let what = "a pull request's label events";
        let listed = self.listed(http, what, asked).await?;
        let marks = listed
            .items()
            .iter()
            .filter(|event| event.label() == label)
            .filter_map(|event| {
                Some(Mark {
                    id: Some(event.id()),
                    by: label_actor(event.actor().map(Into::into), event.added())?,
                    at: event.at(),
                    into: event.added(),
                    named: None,
                })
            })
            .collect();
        Ok((marks, listed.whole()))
    }

    /// The comments on pull request `number`, those the forge itself wrote
    /// left out, with whether they were read whole: one the forge names no
    /// time of a change of counts as edited.
    pub(super) async fn commented(
        &self,
        http: &(dyn DynHttp + '_),
        number: u64,
    ) -> Result<(Vec<Said>, bool), Unpolled> {
        let asked = self.repository()?.comments(On::Pull(number));
        let what = "a pull request's comments";
        let listed = self.listed(http, what, asked).await?;
        let said = listed
            .items()
            .iter()
            .filter(|comment| !comment.system())
            .filter_map(|comment| {
                Some(Said {
                    id: Some(comment.id()),
                    by: comment.author()?.into(),
                    at: comment.created(),
                    body: comment.body().to_owned(),
                    edited: comment.updated() != Some(comment.created()),
                })
            })
            .collect();
        Ok((said, listed.whole()))
    }

    /// The reviews of pull request `number` on GitHub or Forgejo, oldest
    /// first: one in a state of `neutral` neither approves nor asks for
    /// changes, and a dismissed one, or one in a state herald does not
    /// know, counts as asking for changes.
    pub(super) async fn reviewed(
        &self,
        http: &(dyn DynHttp + '_),
        number: u64,
        neutral: &[&str],
    ) -> Result<Reviews, Unpolled> {
        let asked = self.repository()?.reviews(number);
        let what = "a pull request's reviews";
        let listed = self.listed(http, what, asked).await?;
        let reviews = listed
            .items()
            .iter()
            .filter_map(|review| {
                Some(Review {
                    approves: match review.said() {
                        _ if review.dismissed() => Some(false),
                        APPROVED => Some(true),
                        state if neutral.contains(&state) => None,
                        _ => Some(false),
                    },
                    by: review.author()?.into(),
                    commit: review.commit().map(ToOwned::to_owned),
                })
            })
            .collect();
        Ok((reviews, listed.whole()))
    }
}
