//! What a homeserver is asked for each step of an announcement, and what
//! its answer says landed.

use herald_chat::{Untaken, sent};
use herald_core::{Announcement, Declined, Entry, NO_PART, Sent, Step, Waits};
use lunarlight_chat::{Posted, Target};
use lunarlight_http::{IdempotencyKey, Request, Response};
use serde_json::{Map, Value, json};

use crate::matrix::{CONTENT, MATRIX, Matrix};
use crate::post::{after, mentioning, thread};
use crate::request::{HTML, posting, recorded, threaded};
use crate::target::once;

/// Why a step cannot be taken before the announcement is posted.
const NO_POST: Declined = Declined::Missing("the announcement's message");
/// Why a message cannot be posted before the one it follows.
const NO_BEFORE: Declined = Declined::Missing("the message before it");
/// Why a post is not recorded: the ledger would hold no message to edit,
/// pin or follow up.
const NO_ID: &str = "the homeserver's answer holds no event id";
/// How Matrix names an event that replaces another.
const REPLACE: &str = "m.replace";
/// What marks an edit's fallback text as an edit, for clients that show
/// edits as messages of their own.
const EDIT_FALLBACK: &str = "* ";

/// Why Matrix cannot take a step.
pub(crate) const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: MATRIX,
        what,
    }
}

/// The message `entry` records the announcement posted as.
pub(crate) fn posted(entry: &Entry) -> Result<Posted, Declined> {
    recorded(entry.message(&Step::Post).ok_or(NO_POST)?)
}

/// What the homeserver's `response` to a message sent to `target` says
/// landed.
pub(crate) fn landed(target: &Target, response: &Response, waits: Waits) -> Sent {
    match target.read(response) {
        Ok(posted) if posted.id().is_none() => Sent::Refused(NO_ID.to_owned()),
        answer => sent(answer, waits),
    }
}

/// The transaction `id` a homeserver takes one message under, however often
/// it is sent.
fn transaction(id: &str) -> Result<IdempotencyKey, Untaken> {
    IdempotencyKey::new(id).map_err(|error| Untaken::Unwritten(error.to_string()))
}

fn at(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// One announcement in the route's room, and what already landed of it.
#[derive(Clone, Copy)]
pub(crate) struct Announcing<'a> {
    pub(crate) matrix: &'a Matrix,
    pub(crate) target: &'a Target,
    pub(crate) announcement: &'a Announcement,
    pub(crate) entry: &'a Entry,
}

impl Announcing<'_> {
    /// The request for `step`; for a pin and an unpin, the one reading the
    /// pins it changes.
    ///
    /// # Errors
    ///
    /// When Matrix cannot take the step, or an earlier step it needs has not
    /// landed.
    pub(crate) fn asked(self, step: &Step) -> Result<Request, Untaken> {
        match step {
            Step::Post => {
                let thread = thread(self.matrix, self.target, self.announcement)?;
                let key = transaction(&self.entry.post_token())?;
                Ok(self.target.request_keyed(&thread, 0, &[], &key)?)
            }
            Step::Chunk(index) => self.chunk(*index),
            Step::Pin | Step::Unpin => Ok(self.target.pins()?),
            Step::Edit { revision, part } => self.edit(revision, *part),
            Step::Delete(part) => {
                let message = recorded(self.entry.part(*part).ok_or(NO_PART)?)?;
                Ok(self.target.delete(&message)?)
            }
            Step::Crosspost => Err(cannot("crosspost").into()),
            Step::OpenThread => Err(cannot("open a thread; its replies are the thread").into()),
            Step::Rename(_) => Err(cannot("rename a thread; its replies are the thread").into()),
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
                Err(cannot("deliver to an inbox").into())
            }
        }
        .map(once)
    }

    /// The message `index` of the announcement, in the thread of its first
    /// and a reply to the one before it.
    fn chunk(self, index: u32) -> Result<Request, Untaken> {
        let root = posted(self.entry)?;
        let before = recorded(self.entry.before(index).ok_or(NO_BEFORE)?)?;
        let thread = thread(self.matrix, self.target, self.announcement)?;
        let key = self.entry.chunk_token(index);
        let index = at(index);
        if let Some(users) = after(self.announcement, &thread, index) {
            let mut content = mentioning(users);
            content.insert("m.relates_to".to_owned(), threaded(&root, &before));
            return Ok(posting(self.matrix, &key, &Value::Object(content))?);
        }
        let earlier: Vec<Posted> = (1..index)
            .map(|_| root.clone())
            .chain(std::iter::once(before))
            .collect();
        let key = transaction(&key)?;
        Ok(self.target.request_keyed(&thread, index, &earlier, &key)?)
    }

    /// The edit replacing the message of `part` with what the announcement
    /// reads there, sent under a transaction of the revision whose digest is
    /// `revision` and when the edit was sent, so a board back at an earlier
    /// revision is not answered with that revision's earlier edit.
    fn edit(self, revision: &str, part: u32) -> Result<Request, Untaken> {
        let message = recorded(self.entry.part(part).ok_or(NO_PART)?)?;
        let sent_at = self
            .entry
            .sent_at(&Step::Edit {
                revision: revision.to_owned(),
                part,
            })
            .map(|at| format!(".{}", at.as_second()))
            .unwrap_or_default();
        let key = format!("{}.{revision}.{part}{sent_at}", self.announcement.key);
        let thread = thread(self.matrix, self.target, self.announcement)?;
        if let Some(users) = after(self.announcement, &thread, at(part)) {
            let content = replacing(&message, &mentioning(users));
            return Ok(posting(self.matrix, &key, &content)?);
        }
        let key = transaction(&key)?;
        Ok(self.target.edit_keyed(&thread, at(part), &message, &key)?)
    }
}

/// The content of the edit replacing `message` with `content`, beside a
/// fallback that pings no one again: `content` marked as an edit, or the mark
/// alone where an event has no room for `content` twice.
fn replacing(message: &Posted, content: &Map<String, Value>) -> Value {
    let marked = |member: &str| {
        let text = content.get(member).and_then(Value::as_str);
        format!("{EDIT_FALLBACK}{}", text.unwrap_or_default())
    };
    let relation = json!({ "rel_type": REPLACE, "event_id": message.id() });
    let whole = json!({
        "msgtype": "m.text",
        "body": marked("body"),
        "format": HTML,
        "formatted_body": marked("formatted_body"),
        "m.mentions": {},
        "m.new_content": content,
        "m.relates_to": relation,
    });
    if whole.to_string().len() <= CONTENT {
        return whole;
    }
    json!({
        "msgtype": "m.text",
        "body": EDIT_FALLBACK,
        "m.mentions": {},
        "m.new_content": content,
        "m.relates_to": relation,
    })
}
