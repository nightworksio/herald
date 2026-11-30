//! A queue whose gesture is a chat gesture reads its forge through the
//! chat gestures herald keeps for its repository, read afresh before each
//! read of its entries, so a mark made since the last read counts at the
//! next, and the role of each maker is read again with it (ADR-0098
//! decision 6).

use std::collections::BTreeMap;
use std::fmt;

use herald_config::MergeQueue;
use herald_core::merging::{ChatKey, ChatMark, Enter, Made};
use herald_kinds::{
    Branched, EnterAsked, Entered, MergeReader, Methods, Plan, Proved, TakenBack, Unpolled,
};
use herald_ports::{Actions, Boxed, DynHttp};

/// Who keeps the gestures of `queue`: herald, where its gesture is a chat
/// gesture, else the forge.
pub(crate) const fn made(queue: &MergeQueue) -> Made {
    match queue.enter {
        Enter::Chat(_) => Made::Chat,
        Enter::Label(_) | Enter::Comment(_) => Made::Forge,
    }
}

/// The key of the chat gestures `queue`'s repository holds.
pub(crate) fn chat_key(queue: &MergeQueue) -> ChatKey {
    ChatKey {
        api: queue.forge.api.clone(),
        repository: queue.forge.repository.clone(),
    }
}

/// A queue's forge reader, its entries read through the chat gestures
/// `store` keeps for `key`.
pub(crate) struct Chatting<'a, A> {
    /// The forge's reader.
    pub(crate) inner: &'a dyn MergeReader,
    /// The store keeping the chat gestures, where one keeps records.
    pub(crate) store: Option<&'a A>,
    /// The repository's chat gestures.
    pub(crate) key: ChatKey,
}

impl<A> fmt::Debug for Chatting<'_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chatting")
            .field("inner", &self.inner)
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl<A: Actions> Chatting<'_, A> {
    /// The chat gestures kept now, by pull request; none where the store
    /// keeps no records.
    async fn marks(&self) -> Result<BTreeMap<u64, Vec<ChatMark>>, Unpolled> {
        let Some(store) = self.store else {
            return Ok(BTreeMap::new());
        };
        store
            .chat_marks(&self.key)
            .await
            .map(|kept| kept.map(|kept| kept.value.pulls).unwrap_or_default())
            .map_err(|error| {
                Unpolled::Unreadable(format!(
                    "herald's record of the chat gestures could not be read: {error}"
                ))
            })
    }
}

impl<A: Actions> MergeReader for Chatting<'_, A> {
    fn branch<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        branch: &'a str,
    ) -> Boxed<'a, Result<Branched, Unpolled>> {
        self.inner.branch(http, branch)
    }

    fn entered<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        branch: &'a str,
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Vec<Entered>, Unpolled>> {
        Box::pin(async move {
            let chat = self.marks().await?;
            let asked = EnterAsked {
                chat: &chat,
                ..asked
            };
            self.inner.entered(http, branch, asked).await
        })
    }

    fn proved<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        entered: &'a Entered,
        branched: &'a Branched,
    ) -> Boxed<'a, Result<Proved, Unpolled>> {
        self.inner.proved(http, entered, branched)
    }

    fn entry<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        pull: (&'a str, u64),
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Option<Entered>, Unpolled>> {
        Box::pin(async move {
            let chat = self.marks().await?;
            let asked = EnterAsked {
                chat: &chat,
                ..asked
            };
            self.inner.entry(http, pull, asked).await
        })
    }

    fn queued<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        number: u64,
    ) -> Boxed<'a, Result<bool, Unpolled>> {
        self.inner.queued(http, number)
    }

    fn taken_back<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        branch: &'a str,
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Vec<TakenBack>, Unpolled>> {
        Box::pin(async move {
            let chat = self.marks().await?;
            let asked = EnterAsked {
                chat: &chat,
                ..asked
            };
            self.inner.taken_back(http, branch, asked).await
        })
    }

    fn took_back<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        pull: (&'a str, u64),
        asked: EnterAsked<'a>,
    ) -> Boxed<'a, Result<Option<TakenBack>, Unpolled>> {
        Box::pin(async move {
            let chat = self.marks().await?;
            let asked = EnterAsked {
                chat: &chat,
                ..asked
            };
            self.inner.took_back(http, pull, asked).await
        })
    }

    fn merged<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        number: u64,
    ) -> Boxed<'a, Result<bool, Unpolled>> {
        self.inner.merged(http, number)
    }

    fn forge_made<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        made: (&'a str, Option<&'a str>),
    ) -> Boxed<'a, Result<Option<Vec<String>>, Unpolled>> {
        self.inner.forge_made(http, made)
    }

    fn methods<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Result<Methods, Unpolled>> {
        self.inner.methods(http)
    }

    fn failed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        failed: (&'a str, &'a str),
    ) -> Boxed<'a, Result<Plan, Unpolled>> {
        self.inner.failed(http, failed)
    }
}

#[cfg(test)]
mod tests;
