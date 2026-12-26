//! What Slack is asked for each step of an announcement, and what its answer
//! to it says.

use herald_chat::{Untaken, kept, sent};
use herald_core::{Announcement, Declined, Entry, Facts, NO_PART, Sent, Step, Waits};
use herald_ports::{Answered as _, Answering as _, Credential, Unread};
use lunarlight_chat::{Act, MOST_ANSWER_BYTES, Posted, Target, Vendor};
use lunarlight_http::{Http, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde::{Deserialize, Serialize};

use crate::post::{offering, thread};
use crate::request::{cannot, webhook_cannot};
use crate::slack::Slack;
use crate::target::posting;

/// Why a step cannot be taken before the announcement is posted.
const NO_POST: Declined = Declined::Missing("the announcement's message");
/// Why a post is not recorded: the ledger would hold no message to edit,
/// pin or follow up.
const NO_TIMESTAMP: &str = "Slack's answer holds no message timestamp";

/// The message whose timestamp is `ts`, as the ledger records it.
///
/// # Errors
///
/// Where `ts` is not written as Slack writes a timestamp.
pub(crate) fn recorded(ts: &str) -> Result<Posted, Untaken> {
    kept(Vendor::Slack, ts, "message's timestamp")
}

/// The message `entry` records the announcement posted as.
pub(crate) fn posted(entry: &Entry) -> Result<Posted, Untaken> {
    recorded(entry.message(&Step::Post).ok_or(NO_POST)?)
}

/// Whether Slack took a message, and the timestamp it gave it.
#[derive(Deserialize, Serialize)]
struct Taken {
    ok: bool,
    ts: String,
}

/// `response`, Slack's answer to a message, which repeats the message: what
/// it says of taking it alone, where the whole is longer than Lunarlight
/// reads.
fn shortened(response: &Response) -> Option<Response> {
    let whole = response.whole();
    if whole.len() <= MOST_ANSWER_BYTES {
        return None;
    }
    let taken: Taken = serde_json::from_slice(whole).ok()?;
    let body = serde_json::to_vec(&taken).ok()?;
    Some(Response::new(
        response.status,
        response.headers.clone(),
        body,
    ))
}

/// What Slack's `response` to a message sent to `target` says landed.
pub(crate) fn landed(target: &Target, response: &Response, waits: Waits) -> Sent {
    match target.read(shortened(response).as_ref().unwrap_or(response)) {
        Ok(posted) if posted.id().is_none() && !target.is_webhook() => {
            Sent::Refused(NO_TIMESTAMP.to_owned())
        }
        answer => sent(answer, waits),
    }
}

/// What a step's answer is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reads {
    /// The message posted or edited.
    Message,
    /// What was done, which leaves no message.
    Done(Act),
}

/// One request to Slack, and what reads its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) request: Request,
    pub(crate) target: Target,
    reads: Reads,
}

impl Asked {
    /// What Slack's `response` says landed.
    pub(crate) fn read(&self, response: &Response, waits: Waits) -> Sent {
        match self.reads {
            Reads::Message => landed(&self.target, response, waits),
            Reads::Done(act) => match self.target.read_act(act, response) {
                Ok(()) => Sent::Landed(Facts::default()),
                Err(error) => sent(Err(error), waits),
            },
        }
    }

    /// `facts` with the message's permalink, asked through `http`, where
    /// Slack gives one. A post whose permalink cannot be read has still
    /// landed.
    pub(crate) async fn linked<H: Http + ?Sized>(
        &self,
        http: &H,
        facts: Facts,
    ) -> Result<Facts, Unread> {
        let link = facts
            .message
            .as_deref()
            .and_then(|ts| self.target.permalink(&recorded(ts).ok()?).ok());
        let Some(link) = link else {
            return Ok(facts);
        };
        let response = http.answer(link).await?;
        Ok(Facts {
            permalink: self.target.read_permalink(&response).ok(),
            ..facts
        })
    }
}

/// The place in a cut of the message `index`.
fn at(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// One announcement, and what already landed of it.
#[derive(Clone, Copy)]
pub(crate) struct Announcing<'a> {
    pub(crate) slack: &'a Slack,
    pub(crate) announcement: &'a Announcement,
    pub(crate) entry: &'a Entry,
}

/// Why Slack takes no `step` of this kind, however it is reached.
const fn unoffered(step: &Step) -> Declined {
    cannot(match step {
        Step::Crosspost => "crosspost",
        Step::OpenThread => "open a thread; its replies are the thread",
        Step::Rename(_) => "rename a thread; its replies are the thread",
        _ => "deliver to an inbox",
    })
}

impl Announcing<'_> {
    /// What Slack is asked for `step`; for an unpin, its channel's pins.
    ///
    /// # Errors
    ///
    /// When this destination cannot take the step, or an earlier step it
    /// needs has not landed.
    pub(crate) fn asked(self, step: &Step) -> Result<Asked, Untaken> {
        match &self.slack.credential {
            Credential::Webhook(url) => self.webhook(url, step),
            Credential::Bot(_) => self.bot(step),
        }
    }

    fn webhook(self, url: &Secret<String>, step: &Step) -> Result<Asked, Untaken> {
        let index = match step {
            Step::Post => 0,
            Step::Chunk(index) => *index,
            Step::Pin => return Err(webhook_cannot("pin").into()),
            Step::Unpin => return Err(webhook_cannot("unpin").into()),
            Step::Edit { .. } => return Err(webhook_cannot("edit a message").into()),
            Step::Delete(_) => return Err(webhook_cannot("delete a message").into()),
            Step::Crosspost
            | Step::OpenThread
            | Step::Rename(_)
            | Step::Deliver(_)
            | Step::Deliveries
            | Step::Updates(_)
            | Step::Deletes => return Err(unoffered(step).into()),
        };
        let mut asked = self.message(posting(self.slack)?, index, &[])?;
        asked.request.url = SecretText::secret(url.clone());
        Ok(asked)
    }

    fn bot(self, step: &Step) -> Result<Asked, Untaken> {
        let (request, target, act) = match step {
            Step::Post => return self.message(posting(self.slack)?, 0, &[]),
            Step::Chunk(index) => {
                let target = posting(self.slack)?;
                return self.message(target, *index, &[posted(self.entry)?]);
            }
            Step::Edit { part, .. } => return self.edit(posting(self.slack)?, *part),
            Step::Pin => {
                let target = posting(self.slack)?;
                (target.pin(&posted(self.entry)?)?, target, Act::Pin)
            }
            Step::Unpin => {
                let target = posting(self.slack)?;
                (target.pinned_messages(None)?, target, Act::Unpin)
            }
            Step::Delete(part) => {
                let target = posting(self.slack)?;
                (target.delete(&self.part(*part)?)?, target, Act::Delete)
            }
            Step::Crosspost
            | Step::OpenThread
            | Step::Rename(_)
            | Step::Deliver(_)
            | Step::Deliveries
            | Step::Updates(_)
            | Step::Deletes => return Err(unoffered(step).into()),
        };
        Ok(Asked {
            request,
            target,
            reads: Reads::Done(act),
        })
    }

    /// The message recorded of `part`.
    fn part(self, part: u32) -> Result<Posted, Untaken> {
        recorded(self.entry.part(part).ok_or(NO_PART)?)
    }

    /// The message `index` of the announcement, posted by `target` after
    /// those `earlier`.
    fn message(self, target: Target, index: u32, earlier: &[Posted]) -> Result<Asked, Untaken> {
        let thread = thread(self.slack, &target, self.announcement)?;
        let request = target.request(&thread, at(index), earlier)?;
        self.saying(request, target, index)
    }

    /// The edit by which `target` shows, in the message recorded of `part`,
    /// what the announcement reads there.
    fn edit(self, target: Target, part: u32) -> Result<Asked, Untaken> {
        let message = self.part(part)?;
        let thread = thread(self.slack, &target, self.announcement)?;
        let request = target.edit(&thread, at(part), &message)?;
        self.saying(request, target, part)
    }

    /// `request`, by which `target` says the message `index`, with the
    /// announcement's buttons where it is the first.
    fn saying(self, request: Request, target: Target, index: u32) -> Result<Asked, Untaken> {
        let request = if index == 0 {
            offering(self.slack, self.announcement, request)?
        } else {
            request
        };
        Ok(Asked {
            request: request.at_most(Request::MOST),
            target,
            reads: Reads::Message,
        })
    }
}
