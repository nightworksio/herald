//! A Queue or Dequeue press finished: the chat gesture recorded for each
//! merge queue of the pull request's repository whose gesture is a chat
//! gesture, with the presser's login, where and when it was made and the
//! post's head; the queue takes it as a forge gesture at its next read,
//! reading the presser's role again before each step (ADR-0098 decision
//! 6). herald writes nothing on the forge for it.

use herald_config::MergeQueue;
use herald_core::merging::{ChatKey, ChatMark, ChatMarks};
use herald_core::{Offer, Permission, Verb};
use herald_kinds::OpenPull;
use herald_ports::{Actions, Store, Written};
use lunarlight_clock::Clock;
use lunarlight_http::Http;
use lunarlight_rand::Random;

use super::Press;
use super::signing::Reading;
use crate::budget::Budgeted;

/// Why a Queue or Dequeue press is refused where no merge queue of the
/// pull request's repository takes a chat gesture.
pub(super) const UNQUEUED: &str = "no merge queue of this repository takes a chat gesture; give a queue of its source enter = { chat = true }";

/// Why a Queue or approving Review press is refused where the post names
/// no head to act on.
const HEADLESS: &str = "the post names no head of the pull request to act on";

/// Why a press is refused where the pull request is no longer open.
const CLOSED: &str = "the pull request is no longer open";

/// Why a Queue press is refused where the newest chat gesture queues it.
const QUEUED_ALREADY: &str = "it is queued already";

/// Why a Dequeue press is refused where no chat gesture queues it.
const UNQUEUED_ALREADY: &str = "no chat gesture queues it";

/// Why a press is refused where other presses kept writing the chat
/// gestures first.
const RACED: &str = "other presses kept writing the repository's chat gestures first; press again";

/// How many times a press writes the chat gestures again after another
/// wrote them first.
const TRIES: usize = 3;

/// How many random bytes a chat gesture's id is drawn from.
const MARK_BYTES: usize = 8;

/// Whether a Queue or approving Review press of `offer` may stand on the
/// pull request as `open` reads it: its head is still the post's.
pub(super) fn unmoved(offer: &Offer, open: &OpenPull) -> Result<(), String> {
    match offer.target.head.as_deref() {
        None => Err(HEADLESS.to_owned()),
        Some(head) if head == open.head => Ok(()),
        Some(_) => Err(format!(
            "its head moved to {} since the post; act on a post of the new head",
            open.head
        )),
    }
}

impl<S: Store, C: Clock, G: Random, H: Http> Press<'_, '_, S, C, G, H> {
    /// The merge queues of `offer`'s repository, read through its source,
    /// whose gesture is a chat gesture.
    pub(super) fn chat_queues(&self, offer: &Offer) -> Vec<&MergeQueue> {
        offer
            .target
            .source
            .as_ref()
            .map(|source| self.config.chat_queues(source, &offer.target.repository))
            .unwrap_or_default()
    }

    /// The least role a presser holds to queue `offer`'s pull request: the
    /// lowest of its chat queues', each of which holds its own maker to its
    /// own at each step.
    pub(super) fn queue_least(&self, offer: &Offer) -> Result<Permission, String> {
        self.chat_queues(offer)
            .iter()
            .map(|queue| queue.least)
            .min()
            .ok_or_else(|| UNQUEUED.to_owned())
    }

    /// The pull request `offer` is of, read now with its source's read
    /// credential.
    pub(super) async fn open(
        &self,
        offer: &Offer,
        reading: &Reading<'_, H>,
    ) -> Result<OpenPull, String> {
        let api = Budgeted::new(reading.api, self.ports.budget, self.ports.clock);
        reading
            .signs
            .head(&api, (&offer.target.repository, offer.target.number))
            .await
            .map_err(herald_kinds::Unpolled::into_reason)?
            .ok_or_else(|| CLOSED.to_owned())
    }

    /// The chat gesture of `offer`'s press by `login` recorded for its
    /// repository: one that queues it where `offer` is a Queue, else one
    /// that takes it out.
    pub(super) async fn chat_marked<A: Actions>(
        &self,
        actions: &A,
        offer: &Offer,
        login: &str,
    ) -> Result<(), String> {
        let queue = self.chat_queues(offer).into_iter().next().ok_or(UNQUEUED)?;
        let key = ChatKey {
            api: queue.forge.api.clone(),
            repository: queue.forge.repository.clone(),
        };
        let into = offer.verb == Verb::Queue;
        let id = self
            .ports
            .signer
            .bytes(MARK_BYTES)
            .ok()
            .and_then(|bytes| <[u8; MARK_BYTES]>::try_from(bytes).ok())
            .map(u64::from_be_bytes)
            .ok_or("the host drew no random bytes for the chat gesture's id")?;
        let mark = ChatMark {
            id,
            into,
            by: login.to_owned(),
            at: self.ports.clock.now(),
            head: offer.target.head.clone().filter(|_| into),
            destination: self.pressed.destination.as_str().to_owned(),
            user: self.pressed.user.clone(),
        };
        let number = offer.target.number;
        for _ in 0..TRIES {
            let kept = actions
                .chat_marks(&key)
                .await
                .map_err(|error| format!("the chat gestures could not be read: {error}"))?;
            let version = kept.as_ref().map(|kept| kept.version);
            let mut marks = kept.map_or_else(|| ChatMarks::new(key.clone()), |kept| kept.value);
            match (into, marks.queued(number)) {
                (true, true) => return Err(QUEUED_ALREADY.to_owned()),
                (false, false) => return Err(UNQUEUED_ALREADY.to_owned()),
                _ => {}
            }
            marks.mark(number, mark.clone());
            match actions.put_chat_marks(&marks, version).await {
                Ok(Written::Written(_)) => return Ok(()),
                Ok(Written::Conflict) => {}
                Err(error) => {
                    return Err(format!("the chat gesture could not be written: {error}"));
                }
            }
        }
        Err(RACED.to_owned())
    }
}
