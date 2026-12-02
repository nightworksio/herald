//! A merge queue's write calls: a pull request given to its forge's merge
//! queue or merge train with the queue's write credential, naming the head
//! the forge must find, or taken out of it again, sent to the forge's API
//! alone (ADR-0087).

use herald_core::Rerun;
use herald_core::merging::{StepKind, Update};
use herald_kinds::{Answered, Done, Entered, Merge, MergeWriter, TakenBack, Unpolled};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, HttpError, Method, Response, Secret};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Forge, Origin, Token};

/// The mutation handing a pull request to GitHub's merge queue, its head
/// named as the head GitHub must find.
const ENQUEUE: &str = "mutation($id: ID!, $head: GitObjectID!) { enqueuePullRequest(input: { pullRequestId: $id, expectedHeadOid: $head }) { mergeQueueEntry { id } } }";

/// The mutation taking a pull request out of GitHub's merge queue.
const DEQUEUE: &str =
    "mutation($id: ID!) { dequeuePullRequest(input: { id: $id }) { mergeQueueEntry { id } } }";

/// What GitLab's cancel of an auto-merge says where it did it.
const CANCELLED: &str = "success";

/// The path, under GitLab's API, naming its version.
const VERSION: &str = "/version";

/// GitLab's call cancelling a merge request's auto-merge, from 19.5.
const AUTO_MERGE_CANCEL: &str = "cancel_auto_merge";

/// GitLab's call cancelling a merge request's auto-merge before 19.5, on a
/// GitLab whose version herald cannot read, and where [`AUTO_MERGE_CANCEL`]
/// answers one of [`UNROUTED`].
const PIPELINE_CANCEL: &str = "cancel_merge_when_pipeline_succeeds";

/// The statuses a GitLab answers a call it does not route with.
const UNROUTED: [u16; 2] = [404, 405];

/// The first GitLab version, as its major and minor, that takes
/// [`AUTO_MERGE_CANCEL`].
const AUTO_MERGE_CANCELS_FROM: (u32, u32) = (19, 5);

/// The most of a forge's refusal herald shows.
const MOST_SAID: usize = 300;

/// What stands in for the write credential wherever a refusal holds it.
const HIDDEN: &str = "[the write credential]";

/// What hands pull requests of one repository to its forge's queue.
#[derive(Debug)]
pub(crate) struct ForgeMergeWriter {
    /// The repository, on its forge.
    pub(crate) origin: Origin,
    /// The forge's GraphQL endpoint, beside its API.
    pub(crate) graphql: String,
    /// The queue's write credential.
    pub(crate) token: Token,
}

#[derive(Deserialize)]
struct Enqueued {
    data: Option<EnqueuedData>,
    #[serde(default)]
    errors: Vec<Said>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnqueuedData {
    enqueue_pull_request: Option<EnqueuedEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnqueuedEntry {
    merge_queue_entry: Option<Value>,
}

#[derive(Deserialize)]
struct Dequeued {
    data: Option<DequeuedData>,
    #[serde(default)]
    errors: Vec<Said>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DequeuedData {
    dequeue_pull_request: Option<EnqueuedEntry>,
}

/// GitLab's answer to cancelling an auto-merge: whether it did, and why
/// not, or the merge request whose auto-merge it cancelled.
#[derive(Deserialize)]
struct Cancelled {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    message: Option<Value>,
    #[serde(default)]
    iid: Option<u64>,
}

/// GitLab's answer naming its version.
#[derive(Deserialize)]
struct Versioned {
    version: String,
}

#[derive(Deserialize)]
struct Said {
    #[serde(default)]
    message: Option<Value>,
    #[serde(default)]
    error: Option<Value>,
}

/// Whether `status` says the forge refused the call outright, as opposed
/// to an answer that may yet change: a timeout or a rate limit.
fn refusing(status: u16) -> bool {
    (400..500).contains(&status) && !matches!(status, 408 | 429)
}

/// `text` as herald shows it: the write credential's value `held`, where
/// it is in it, hidden, control characters dropped, and at most
/// [`MOST_SAID`] characters.
fn shown(text: &str, held: Option<&str>) -> String {
    let hidden = match held.filter(|held| !held.is_empty()) {
        Some(held) => text.replace(held, HIDDEN),
        None => text.to_owned(),
    };
    hidden
        .chars()
        .filter(|character| !character.is_control())
        .take(MOST_SAID)
        .collect()
}

/// What `said` says, each message as its text.
fn messages(said: &[Said]) -> String {
    said.iter()
        .filter_map(|said| said.message.as_ref().or(said.error.as_ref()))
        .map(|message| match message {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// What `answer` says, without the credential's value `held`.
fn said_of(answer: &Response, held: Option<&str>) -> String {
    let said = serde_json::from_slice::<Said>(&answer.body)
        .map(|said| messages(&[said]))
        .unwrap_or_default();
    let said = if said.is_empty() {
        format!("the forge answered {}", answer.status)
    } else {
        format!("the forge answered {}: {said}", answer.status)
    };
    shown(&said, held)
}

/// The refusal `answer` holds, said without the credential's value `held`.
fn refusal(answer: &Response, held: Option<&str>) -> Answered {
    Answered::Refused(said_of(answer, held))
}

/// A reader of a GitHub mutation's answer body: its errors, and whether it
/// names the merge queue entry it acted on.
type MutationRead = fn(&[u8]) -> Option<(Vec<Said>, bool)>;

/// A reader of GitLab's answer to a write, the write credential held as
/// the second argument hidden in any refusal.
type WriteRead = fn(&Response, Option<&str>) -> Answered;

/// What GitHub's answer to a mutation says, its body read by `read` as
/// its errors and whether it names the merge queue entry it acted on.
fn github_answered(answer: &Response, held: Option<&str>, read: MutationRead) -> Answered {
    if refusing(answer.status) {
        return refusal(answer, held);
    }
    if !answer.succeeded() {
        return Answered::Lost;
    }
    let Some((errors, entry)) = read(&answer.body) else {
        return Answered::Lost;
    };
    if !errors.is_empty() {
        let said = format!("GitHub refused it: {}", messages(&errors));
        return Answered::Refused(shown(&said, held));
    }
    if entry {
        Answered::Done
    } else {
        Answered::Lost
    }
}

/// The errors of GitHub's answer to the enqueue, and whether it names the
/// entry it made.
fn enqueued(body: &[u8]) -> Option<(Vec<Said>, bool)> {
    let enqueued = serde_json::from_slice::<Enqueued>(body).ok()?;
    let entry = enqueued
        .data
        .and_then(|data| data.enqueue_pull_request)
        .and_then(|enqueued| enqueued.merge_queue_entry);
    Some((enqueued.errors, entry.is_some()))
}

/// The errors of GitHub's answer to the dequeue, and whether it names the
/// entry it took out.
fn dequeued(body: &[u8]) -> Option<(Vec<Said>, bool)> {
    let dequeued = serde_json::from_slice::<Dequeued>(body).ok()?;
    let entry = dequeued
        .data
        .and_then(|data| data.dequeue_pull_request)
        .and_then(|dequeued| dequeued.merge_queue_entry);
    Some((dequeued.errors, entry.is_some()))
}

/// The call cancelling an auto-merge that the GitLab whose answer to
/// [`VERSION`] is `answer` takes, and the call made where it answers one of
/// [`UNROUTED`]: [`AUTO_MERGE_CANCEL`] falling back to [`PIPELINE_CANCEL`]
/// from [`AUTO_MERGE_CANCELS_FROM`], else [`PIPELINE_CANCEL`] alone, which a
/// GitLab whose version herald cannot read is asked too.
fn cancelling(answer: &Result<Response, HttpError>) -> (&'static str, Option<&'static str>) {
    let version = answer
        .as_ref()
        .ok()
        .filter(|answer| answer.succeeded())
        .and_then(|answer| serde_json::from_slice::<Versioned>(&answer.body).ok())
        .and_then(|versioned| {
            let mut parts = versioned.version.splitn(3, '.');
            let major = parts.next()?.parse::<u32>().ok()?;
            let minor: String = parts
                .next()?
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            Some((major, minor.parse::<u32>().ok()?))
        });
    match version {
        Some(version) if version >= AUTO_MERGE_CANCELS_FROM => {
            (AUTO_MERGE_CANCEL, Some(PIPELINE_CANCEL))
        }
        _ => (PIPELINE_CANCEL, None),
    }
}

/// Whether `answer` is one of [`UNROUTED`].
fn unrouted(answer: &Result<Response, HttpError>) -> bool {
    answer
        .as_ref()
        .is_ok_and(|answer| UNROUTED.contains(&answer.status))
}

/// What GitLab's answer to cancelling the auto-merge says: a 201 whose
/// status is not `success` is a refusal, saying its message.
fn gitlab_cancelled(answer: &Response, held: Option<&str>) -> Answered {
    if refusing(answer.status) {
        return refusal(answer, held);
    }
    if !answer.succeeded() {
        return Answered::Lost;
    }
    match serde_json::from_slice::<Cancelled>(&answer.body) {
        Ok(cancelled) if cancelled.status.as_deref() == Some(CANCELLED) => Answered::Done,
        Ok(Cancelled {
            status: None,
            iid: Some(_),
            ..
        }) => Answered::Done,
        Ok(Cancelled {
            status: Some(status),
            message,
            ..
        }) => {
            let said = message.map_or_else(
                || format!("GitLab answered {status}"),
                |message| {
                    format!(
                        "GitLab answered {status}: {}",
                        messages(&[Said {
                            message: Some(message),
                            error: None,
                        }])
                    )
                },
            );
            Answered::Refused(shown(&said, held))
        }
        _ => Answered::Lost,
    }
}

/// What GitLab's answer to adding the merge request to the train says.
fn gitlab_handed(answer: &Response, held: Option<&str>) -> Answered {
    if refusing(answer.status) {
        refusal(answer, held)
    } else if answer.succeeded() {
        Answered::Done
    } else {
        Answered::Lost
    }
}

impl ForgeMergeWriter {
    /// The write credential, where it holds one now.
    fn held(&self) -> Option<Secret> {
        match &self.token {
            Token::Named(secret) | Token::Run(secret) => Some(secret.clone()),
            Token::Minted(minted) => minted.current(),
        }
    }

    /// The GraphQL request posting `body` to GitHub with the write
    /// credential.
    fn mutation(&self, body: &Value) -> herald_ports::Request {
        let request = crate::graphql::posted(&self.graphql, body, self.origin.reading().parse);
        crate::forge::authorized(Forge::GitHub, request, Some(&self.token))
    }

    /// The node id GitHub names the pull request by, or why there is none.
    fn node(id: Option<&str>, doing: &str) -> Result<String, Unpolled> {
        id.map(str::to_owned).ok_or_else(|| {
            Unpolled::Unreadable(format!(
                "GitHub named no node id for the pull request, so it cannot be {doing}"
            ))
        })
    }

    /// The request handing `entered` over, or why none can be made.
    fn request(&self, entered: &Entered) -> Result<herald_ports::Request, Unpolled> {
        match self.origin.forge() {
            Forge::GitHub => {
                let id = Self::node(entered.id.as_deref(), "handed to the merge queue")?;
                Ok(self.mutation(&json!({
                    "query": ENQUEUE,
                    "variables": { "id": id, "head": entered.head },
                })))
            }
            Forge::GitLab => {
                let body = json!({ "sha": entered.head, "auto_merge": true });
                let path = format!("/merge_trains/merge_requests/{}", entered.number);
                Ok(self
                    .origin
                    .checked()?
                    .sent(Method::Post, &path, &body, &self.token))
            }
            Forge::Forgejo => Err(Unpolled::Unreadable(
                crate::options::FORGEJO_QUEUELESS.to_owned(),
            )),
        }
    }

    /// The request taking `taken` out of the forge's queue, GitLab's by the
    /// call its version `cancels` takes, or why none can be made.
    fn taking(
        &self,
        taken: &TakenBack,
        cancels: &str,
    ) -> Result<herald_ports::Request, Unpolled> {
        match self.origin.forge() {
            Forge::GitHub => {
                let id = Self::node(taken.id.as_deref(), "taken out of the merge queue")?;
                Ok(self.mutation(&json!({ "query": DEQUEUE, "variables": { "id": id } })))
            }
            Forge::GitLab => {
                let path = format!("/merge_requests/{}/{cancels}", taken.number);
                Ok(self
                    .origin
                    .checked()?
                    .sent(Method::Post, &path, &json!({}), &self.token))
            }
            Forge::Forgejo => Err(Unpolled::Unreadable(
                crate::options::FORGEJO_QUEUELESS.to_owned(),
            )),
        }
    }

    /// What `answer` says, read per forge as `github` or `gitlab` reads it,
    /// the write credential hidden in any refusal.
    fn answered(
        &self,
        answer: &Result<Response, HttpError>,
        (github, gitlab): (MutationRead, WriteRead),
    ) -> Answered {
        let Ok(answer) = answer else {
            return Answered::Lost;
        };
        let held = self.held();
        let held = held.as_ref().map(Secret::expose);
        match self.origin.forge() {
            Forge::GitHub => github_answered(answer, held, github),
            Forge::GitLab | Forge::Forgejo => gitlab(answer, held),
        }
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
            let request = self.request(entered)?;
            let answer = Erased(write).send(request).await;
            Ok(self.answered(&answer, (enqueued, gitlab_handed)))
        })
    }

    fn take_out<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        taken: &'a TakenBack,
    ) -> Boxed<'a, Result<Answered, Unpolled>> {
        Box::pin(async move {
            let (cancels, unrouted_by) = if self.origin.forge() == Forge::GitLab {
                let asked = self.origin.rooted(VERSION, Some(&self.token));
                cancelling(&Erased(write).send(asked).await)
            } else {
                (AUTO_MERGE_CANCEL, None)
            };
            let mut answer = Erased(write).send(self.taking(taken, cancels)?).await;
            if let Some(fallback) = unrouted_by
                && unrouted(&answer)
            {
                answer = Erased(write).send(self.taking(taken, fallback)?).await;
            }
            Ok(self.answered(&answer, (dequeued, gitlab_cancelled)))
        })
    }

    fn update<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        entered: &'a Entered,
        update: Update,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let request = self.updating(entered, update)?;
            let answer = Erased(write).send(request).await;
            Ok(self.done(&answer, StepKind::Update))
        })
    }

    fn merge<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        merge: Merge<'a>,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let request = self.merging(merge)?;
            let answer = Erased(write).send(request).await;
            Ok(self.done(&answer, StepKind::Merge))
        })
    }

    fn rerun<'a>(
        &'a self,
        write: &'a dyn DynHttp,
        job: &'a Rerun,
    ) -> Boxed<'a, Result<Done, Unpolled>> {
        Box::pin(async move {
            let request = self.rerunning(job)?;
            let answer = Erased(write).send(request).await;
            Ok(self.done(&answer, StepKind::Rerun))
        })
    }

    fn pins_update(&self) -> bool {
        self.origin.forge() == Forge::GitHub
    }
}

mod owning;

#[cfg(test)]
mod tests;
