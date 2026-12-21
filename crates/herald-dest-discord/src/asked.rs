//! What Discord is asked for each step of an announcement, and what its
//! answer to it says.

use std::sync::Arc;

use herald_chat::sent;
use herald_core::{
    Announcement, Chore, Declined, Delivery, Entry, Facts, NO_PART, Sent, Step, Waits,
    already_deleted, digest,
};
use herald_ports::Credential;
use lunarlight_chat::{self as chat, Error, MOST_DISCORD_NONCE_CHARS, Posted, Target, Thread};
use lunarlight_http::{IdempotencyKey, Request, Response};
use lunarlight_secret::Secret;

use crate::acts::{Act, lacked};
use crate::discord::{DISCORD, Discord};
use crate::post::{Opening, thread, thread_name, worded};
use crate::request::{self, Untaken, channel, posted, recorded, threaded, webhook_cannot};
use crate::target::{addressed, hooked, placed, posting};

/// Why a post is not recorded: the ledger would hold no message to edit,
/// pin or follow up.
const NO_ID: &str = "Discord's answer holds no id";
/// Why a thread cannot be renamed: it is not recorded.
const NO_THREAD: Declined = Declined::Missing("the thread opened from the announcement");
/// Why a pin cannot be taken off: the store remembers none.
const NO_PIN: Declined = Declined::Missing("the route's earlier pin");
/// Why Discord takes no delivery to an inbox.
const NO_INBOX: Declined = Declined::Cannot {
    platform: DISCORD,
    what: "deliver to an inbox",
};

/// What a step's answer is read as.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reads {
    /// The message posted or edited, its thread recorded where it opened
    /// one.
    Message { opens: bool },
    /// The thread opened from the message.
    Thread(Posted),
    /// What was done, which records these facts.
    Done(chat::Act, Facts),
}

/// One request to Discord, and what reads its answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) request: Request,
    target: Target,
    reads: Reads,
}

impl Asked {
    /// What Discord's `response` to `step`, the bot's `act` where a bot took
    /// it, says landed.
    pub(crate) fn read(
        &self,
        (step, act): (&Step, Option<Act>),
        response: &Response,
        waits: Waits,
    ) -> Sent {
        let facts = match &self.reads {
            Reads::Message { opens } => self.target.read(response).map(|posted| {
                posted.id().map(|message| Facts {
                    message: Some(message.to_owned()),
                    thread: posted.thread().filter(|_| *opens).map(ToOwned::to_owned),
                    permalink: None,
                })
            }),
            Reads::Thread(message) => self.target.read_opened(message, response).map(|opened| {
                Some(Facts {
                    thread: opened.thread().map(ToOwned::to_owned),
                    ..Facts::default()
                })
            }),
            Reads::Done(act, facts) => self
                .target
                .read_act(*act, response)
                .map(|()| Some(facts.clone())),
        };
        match facts {
            Ok(facts) => facts.map_or_else(|| Sent::Refused(NO_ID.to_owned()), Sent::Landed),
            Err(_) if already_deleted(step, response.status) => Sent::Landed(Facts::default()),
            Err(error) => failed(&error, act, waits),
        }
    }
}

/// What `error`, Discord's answer to the bot's `act`, means: when to ask
/// again, or why Discord refused, and where it says the bot lacks a
/// permission, the permissions the act needs.
pub(crate) fn failed(error: &Error, act: Option<Act>, waits: Waits) -> Sent {
    match (sent(Err(error.clone()), waits), act) {
        (Sent::Refused(_), Some(act)) if lacked(error) => {
            Sent::Refused(herald_chat::lacking(error, &act.missing()))
        }
        (sent, _) => sent,
    }
}

/// One announcement, delivered as its route says, and what already landed of
/// it.
#[derive(Clone, Copy)]
pub(crate) struct Announcing<'a> {
    pub(crate) discord: &'a Discord,
    pub(crate) announcement: &'a Announcement,
    pub(crate) delivery: &'a Delivery,
    pub(crate) entry: &'a Entry,
}

impl Announcing<'_> {
    /// What Discord is asked for `step`.
    ///
    /// # Errors
    ///
    /// When this destination cannot take the step, or an earlier step it
    /// needs has not landed.
    pub(crate) fn asked(self, step: &Step) -> Result<Asked, Untaken> {
        match &self.discord.credential {
            Credential::Webhook(url) => self.webhook(url, step),
            Credential::Bot(token) => self.bot(token, step),
        }
    }

    fn webhook(self, url: &Secret<String>, step: &Step) -> Result<Asked, Untaken> {
        let declined = match step {
            Step::Post => return self.hooked_post(url),
            Step::Chunk(index) => return self.hooked_chunk(url, *index),
            Step::Edit { part, .. } => return self.hooked_edit(url, *part),
            Step::Delete(part) => return self.hooked_deletion(url, *part),
            Step::Crosspost => webhook_cannot("crosspost"),
            Step::OpenThread => webhook_cannot("open a thread from a message"),
            Step::Pin => webhook_cannot("pin"),
            Step::Unpin => webhook_cannot("unpin"),
            Step::Rename(_) => webhook_cannot("rename a thread"),
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => NO_INBOX,
        };
        Err(declined.into())
    }

    fn hooked_post(self, url: &Secret<String>) -> Result<Asked, Untaken> {
        let opens = self.discord.route.forum;
        let target = posting(self.discord)?;
        let request = target.request(&*self.thread()?, 0, &[])?;
        let request = self.worded(request, opens.then_some(Opening::Hooked))?;
        Ok(Asked {
            request: addressed(url, request, false)?,
            target,
            reads: Reads::Message { opens },
        })
    }

    fn hooked_chunk(self, url: &Secret<String>, index: u32) -> Result<Asked, Untaken> {
        let opened = request::thread(self.entry)?.map(threaded).transpose()?;
        let target = hooked(self.discord, opened.is_some())?;
        let request = target.request(&*self.thread()?, at(index), opened.as_slice())?;
        Ok(Asked {
            request: addressed(url, request, false)?,
            target,
            reads: Reads::Message { opens: false },
        })
    }

    fn hooked_edit(self, url: &Secret<String>, part: u32) -> Result<Asked, Untaken> {
        let (target, message) = self.hooked_message(part)?;
        let request = target.edit(&*self.thread()?, at(part), &message)?;
        let first = part == 0;
        Ok(Asked {
            request: addressed(url, self.edited(request, first)?, first)?,
            target,
            reads: Reads::Message { opens: false },
        })
    }

    fn hooked_deletion(self, url: &Secret<String>, part: u32) -> Result<Asked, Untaken> {
        let (target, message) = self.hooked_message(part)?;
        Ok(Asked {
            request: addressed(url, target.delete(&message)?, false)?,
            target,
            reads: done(chat::Act::Delete),
        })
    }

    /// The webhook's message of `part`, in the thread recorded where one is,
    /// and the webhook as it reaches it.
    fn hooked_message(self, part: u32) -> Result<(Target, Posted), Untaken> {
        let message = self.entry.part(part).ok_or(NO_PART)?;
        let posted = recorded(message)?;
        let Some(thread) = request::thread(self.entry)? else {
            return Ok((hooked(self.discord, false)?, posted));
        };
        let posted = Posted::kept_in_thread(posted.vendor(), message, thread)?;
        Ok((hooked(self.discord, true)?, posted))
    }

    fn bot(self, token: &Secret<String>, step: &Step) -> Result<Asked, Untaken> {
        let channel = channel(self.discord)?;
        match step {
            Step::Post => self.bot_post(),
            Step::Crosspost => {
                let message = posted(self.entry)?;
                let target = placed(self.discord, token, channel)?;
                let facts = Facts {
                    message: Some(message.to_owned()),
                    ..Facts::default()
                };
                Ok(Asked {
                    request: target.crosspost(&recorded(message)?)?,
                    target,
                    reads: Reads::Done(chat::Act::Crosspost, facts),
                })
            }
            Step::OpenThread => {
                let message = recorded(posted(self.entry)?)?;
                let target = placed(self.discord, token, channel)?;
                Ok(Asked {
                    request: target.open_thread(&message, &thread_name(self.announcement))?,
                    target,
                    reads: Reads::Thread(message),
                })
            }
            Step::Chunk(index) => {
                let place = request::thread(self.entry)?.unwrap_or(channel);
                let target = placed(self.discord, token, place)?;
                let nonce = chunk_nonce(self.announcement, *index, self.entry);
                Ok(Asked {
                    request: keyed(&target, &*self.thread()?, *index, &nonce)?,
                    target,
                    reads: Reads::Message { opens: false },
                })
            }
            Step::Pin => {
                let message = recorded(posted(self.entry)?)?;
                let target = posting(self.discord)?;
                Ok(Asked {
                    request: target.pin(&message)?,
                    target,
                    reads: done(chat::Act::Pin),
                })
            }
            Step::Unpin => {
                recorded(posted(self.entry)?)?;
                let earlier = self.announcement.replaces.as_deref().ok_or(NO_PIN)?;
                let target = posting(self.discord)?;
                Ok(Asked {
                    request: target.unpin(&recorded(earlier)?)?,
                    target,
                    reads: done(chat::Act::Unpin),
                })
            }
            Step::Edit { part, .. } => {
                let (target, message) = self.bot_message(token, channel, *part)?;
                let request = target.edit(&*self.thread()?, at(*part), &message)?;
                Ok(Asked {
                    request: self.edited(request, *part == 0)?,
                    target,
                    reads: Reads::Message { opens: false },
                })
            }
            Step::Delete(part) => {
                let (target, message) = self.bot_message(token, channel, *part)?;
                Ok(Asked {
                    request: target.delete(&message)?,
                    target,
                    reads: done(chat::Act::Delete),
                })
            }
            Step::Rename(_) => {
                let opened = request::thread(self.entry)?.ok_or(NO_THREAD)?;
                let target = placed(self.discord, token, opened)?;
                let name = thread_name(self.announcement);
                Ok(Asked {
                    request: target.rename_thread(&threaded(opened)?, &name)?,
                    target,
                    reads: done(chat::Act::Rename),
                })
            }
            Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
                Err(NO_INBOX.into())
            }
        }
    }

    /// The bot's post: a message, or in a forum a post of its own.
    fn bot_post(self) -> Result<Asked, Untaken> {
        let opens = self.discord.route.forum;
        let target = posting(self.discord)?;
        let thread = self.thread()?;
        let request = if opens {
            target.request(&thread, 0, &[])?
        } else {
            let key = self.announcement.key.to_string();
            keyed(
                &target,
                &thread,
                0,
                &key.chars()
                    .take(MOST_DISCORD_NONCE_CHARS)
                    .collect::<String>(),
            )?
        };
        Ok(Asked {
            request: self.worded(request, opens.then_some(Opening::Started))?,
            target,
            reads: Reads::Message { opens },
        })
    }

    /// The bot's message of `part`, and where it is: the route's `channel`,
    /// a forum post's thread, or the thread its chunks follow in.
    fn bot_message(
        self,
        token: &Secret<String>,
        channel: &str,
        part: u32,
    ) -> Result<(Target, Posted), Untaken> {
        let message = recorded(self.entry.part(part).ok_or(NO_PART)?)?;
        let place = match (part, self.discord.route.forum) {
            (0, false) => channel,
            _ => request::thread(self.entry)?.unwrap_or(channel),
        };
        Ok((placed(self.discord, token, place)?, message))
    }

    fn thread(self) -> Result<Arc<Thread>, Untaken> {
        thread(self.discord, self.announcement, self.delivery)
    }

    /// `request`, an edit, in herald's own words where it is of the `first`
    /// message.
    fn edited(self, request: Request, first: bool) -> Result<Request, Untaken> {
        if first {
            self.worded(request, None)
        } else {
            Ok(request)
        }
    }

    fn worded(self, request: Request, opening: Option<Opening>) -> Result<Request, Untaken> {
        worded(self.discord, self.announcement, request, opening)
    }
}

/// The requests doing `housekeeping` to the thread `thread`, each sent once
/// the one before it landed, and the target and the act that read their
/// answers.
pub(crate) fn chores(
    discord: &Discord,
    housekeeping: Chore,
    thread: &str,
) -> Result<(Target, chat::Act, Vec<Request>), Untaken> {
    let token = discord
        .credential
        .bot()
        .ok_or(webhook_cannot("archive or lock a thread"))?;
    let target = placed(discord, token, thread)?;
    let opened = threaded(thread)?;
    Ok(match housekeeping {
        Chore::Archive => {
            let archive = target.archive_thread(&opened)?;
            (target, chat::Act::Archive, vec![archive])
        }
        Chore::Lock => {
            let lock = target.lock_thread(&opened)?;
            (target, chat::Act::Lock, lock)
        }
    })
}

/// An act done, which records nothing.
fn done(act: chat::Act) -> Reads {
    Reads::Done(act, Facts::default())
}

/// The place in a cut of the message `index`.
fn at(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// Message `index` of `thread`, posted by `target` under `nonce`. It is sent
/// once a run: Discord remembers a nonce for a few minutes, so a message is
/// sent again only by a run that found it did not land.
fn keyed(target: &Target, thread: &Thread, index: u32, nonce: &str) -> Result<Request, Untaken> {
    let key = IdempotencyKey::new(nonce).map_err(|error| Untaken::Unwritten(error.to_string()))?;
    let mut request = target.request_keyed(thread, at(index), &[], &key)?;
    request.repeatable = false;
    Ok(request)
}

/// The nonce of a bot's overflow chunk `index`: a digest of the
/// announcement's key, the index and the revision `entry` brings the post
/// to where it records one, as long as Discord takes.
fn chunk_nonce(announcement: &Announcement, index: u32, entry: &Entry) -> String {
    let revised = entry
        .revision
        .as_ref()
        .map(|revision| format!("/{}", revision.digest))
        .unwrap_or_default();
    digest(&format!("{}/{index}{revised}", announcement.key))
        .chars()
        .take(MOST_DISCORD_NONCE_CHARS)
        .collect()
}
