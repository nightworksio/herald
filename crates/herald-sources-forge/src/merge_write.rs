//! A merge queue's write calls through Lunarlight's client, with the
//! queue's write credential and to the forge's API alone: a pull request
//! handed to its forge's merge queue or merge train, naming the head the
//! forge must find, or taken out of it again; and the steps of herald's own
//! queue (ADR-0087, ADR-0149).

use herald_core::Rerun;
use herald_core::merging::{Message, Method, Update};
use herald_kinds::{Answered, Done, Entered, Merge, MergeWriter, TakenBack, Unpolled};
use herald_ports::Boxed;
use lunarlight_forge::{Error, Flow, Kind, MergeMethod, Repository, run};
use lunarlight_http::DynHttp;

use crate::asked::{polled, refusing};
use crate::{Forge, Origin, Token};

/// What a write is of, where it is not sent.
const WRITTEN: &str = "the pull request";

/// Why a merge by a method the forge has no call for is not sent.
const NO_SUCH_METHOD: &str = "the forge has no merge by this method, so nothing was sent";

/// The most of a forge's refusal herald shows.
const MOST_SAID: usize = 300;

/// What stands in for the write credential wherever a refusal holds it.
const HIDDEN: &str = "[the write credential]";

/// The fewest characters of the write credential that are taken for a part
/// of it where a refusal is cut short within it.
const LEAST_PART: usize = 8;

/// What hands pull requests of one repository to its forge's queue.
#[derive(Debug)]
pub(crate) struct ForgeMergeWriter {
    /// The repository, on its forge.
    pub(crate) origin: Origin,
    /// The queue's write credential.
    pub(crate) token: Token,
    /// Its forge's GraphQL endpoint.
    pub(crate) graphql: String,
}

/// `text` with the write credential `held` hidden in it, and the part of it
/// that `text`, cut short, may end in.
fn hidden(text: &str, held: &str) -> String {
    let text = text.replace(held, HIDDEN);
    let part = (LEAST_PART..held.len())
        .rev()
        .filter_map(|end| held.get(..end))
        .find_map(|part| text.strip_suffix(part));
    match part {
        Some(before) => format!("{before}{HIDDEN}"),
        None => text,
    }
}

/// `text` as herald shows it: the write credential's value `held`, where
/// it is in it, hidden, control characters dropped, and at most
/// [`MOST_SAID`] characters.
fn shown(text: &str, held: Option<&str>) -> String {
    let text = match held.filter(|held| !held.is_empty()) {
        Some(held) => hidden(text, held),
        None => text.to_owned(),
    };
    text.chars()
        .filter(|character| !character.is_control())
        .take(MOST_SAID)
        .collect()
}

/// `method` as Lunarlight names it on `forge`: a GitLab merges by the
/// method its project is set to, squashed or not.
const fn method(forge: Forge, method: Method) -> Option<MergeMethod> {
    Some(match (forge, method) {
        (_, Method::Squash) => MergeMethod::Squash,
        (Forge::GitLab, _) | (_, Method::Merge) => MergeMethod::Merge,
        (_, Method::Rebase) => MergeMethod::Rebase,
        (_, Method::FastForward) => MergeMethod::FastForward,
        (_, Method::Repository) => return None,
    })
}

impl ForgeMergeWriter {
    /// The repository, asked with the write credential.
    fn repository(&self) -> Result<Repository, Unpolled> {
        polled(WRITTEN, self.origin.written(&self.token, &self.graphql))
    }

    /// The repository of a forge that has a merge queue, asked with the
    /// write credential.
    fn queued(&self) -> Result<Repository, Unpolled> {
        if self.origin.forge() == Forge::Forgejo {
            return Err(Unpolled::Unreadable(
                crate::options::FORGEJO_QUEUELESS.to_owned(),
            ));
        }
        self.repository()
    }

    /// What the forge said where `error` is its refusal, the write
    /// credential hidden in it: none where it says neither that it did what
    /// it was asked nor that it did not.
    fn refusal(&self, error: &Error) -> Option<String> {
        let refused = match (error.reason(), error.status()?) {
            (_, status) if refusing(status) => format!("the forge answered {status}"),
            (Kind::Declined | Kind::RateLimited, 200..300) => "the forge refused it".to_owned(),
            _ => return None,
        };
        let said = match error.said() {
            Some(said) => format!("{refused}: {}", said.as_str()),
            None => refused,
        };
        let held = self.token.held();
        Some(shown(
            &said,
            held.as_ref().map(|held| held.expose().as_str()),
        ))
    }

    /// What the forge answers the queue's call `asked`, sent through
    /// `write`.
    async fn answered<F>(&self, write: &dyn DynHttp, asked: F) -> Answered
    where
        F: Flow<Output = (), Error = Error>,
    {
        match run(asked, write).await {
            Ok(()) => Answered::Done,
            Err(error) => self
                .refusal(&error)
                .map_or(Answered::Lost, Answered::Refused),
        }
    }

    /// What the forge answers the step `asked` of herald's own queue, sent
    /// through `write`.
    async fn done<F>(&self, write: &dyn DynHttp, asked: F) -> Done
    where
        F: Flow<Error = Error>,
    {
        match run(asked, write).await {
            Ok(_) => Done::Took,
            Err(error) => self.refusal(&error).map_or(Done::Lost, Done::Refused),
        }
    }
}

/// How `update` brings a branch up to date on `forge`: GitHub and GitLab
/// each have one way alone.
const fn updating(forge: Forge, update: Update) -> lunarlight_forge::Update {
    match (forge, update) {
        (Forge::GitHub, _) | (Forge::Forgejo, Update::Merge) => lunarlight_forge::Update::Merge,
        (Forge::GitLab, _) | (Forge::Forgejo, Update::Rebase) => lunarlight_forge::Update::Rebase,
    }
}

impl MergeWriter for ForgeMergeWriter {
    fn api(&self) -> &str {
        self.origin.api()
    }

    fn hand_off<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        entered: &'a Entered,
    ) -> Boxed<'a, Result<Answered, Unpolled>> {
        Box::pin(async move {
            let asked = polled(
                WRITTEN,
                self.queued()?.enqueue(entered.number, &entered.head),
            )?;
            Ok(self
                .answered(write, named(asked, entered.id.as_deref()))
                .await)
        })
    }

    fn take_out<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        taken: &'a TakenBack,
    ) -> Boxed<'a, Result<Answered, Unpolled>> {
        Box::pin(async move {
            let asked = polled(WRITTEN, self.queued()?.dequeue(taken.number))?;
            Ok(self
                .answered(write, named(asked, taken.id.as_deref()))
                .await)
        })
    }

    fn update<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        entered: &'a Entered,
        update: Update,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let update = updating(self.origin.forge(), update);
            let repository = self.repository()?;
            let asked = repository.update_branch(entered.number, update, &entered.head);
            let asked = polled(WRITTEN, asked)?;
            Ok(match run(asked, write).await {
                Ok(()) => Done::Took,
                Err(error) => match (self.refusal(&error), error.reason()) {
                    (Some(said), Kind::Conflict) => Done::Conflict(said),
                    (Some(said), _) => Done::Refused(said),
                    (None, _) => Done::Lost,
                },
            })
        })
    }

    fn merge<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        merge: Merge<'a>,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let unnamed = || Unpolled::Unreadable(NO_SUCH_METHOD.to_owned());
            let entered = merge.entered;
            let by = method(self.origin.forge(), merge.method).ok_or_else(unnamed)?;
            let mut asked = lunarlight_forge::Merge::new(by, &entered.head);
            if merge.message == Message::Pull && merge.method.messaged() {
                asked = asked.title(&entered.title).message(&entered.body);
            }
            let asked = match self.repository()?.merge(entered.number, &asked) {
                Err(error) if error.reason() == Kind::Unsupported => return Err(unnamed()),
                asked => polled(WRITTEN, asked)?,
            };
            Ok(self.done(write, asked).await)
        })
    }

    fn rerun<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        job: &'a Rerun,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let job = crate::rerunner::id(&job.job)?;
            let asked = polled(WRITTEN, self.repository()?.rerun_job(job))?;
            Ok(self.done(write, asked).await)
        })
    }

    fn pins_update(&self) -> bool {
        self.origin.forge() == Forge::GitHub
    }
}

/// `asked` of the pull request GitHub's GraphQL API names `id`, where it
/// was read with one: else Lunarlight reads it first.
fn named(asked: lunarlight_forge::Queueing, id: Option<&str>) -> lunarlight_forge::Queueing {
    match id {
        Some(id) => asked.with_node(id),
        None => asked,
    }
}

#[cfg(test)]
mod tests;
