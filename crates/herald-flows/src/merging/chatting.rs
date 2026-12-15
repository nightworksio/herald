//! A queue one of whose gestures is a chat gesture or a rule reads its
//! forge through the chat gestures and rule entries herald keeps for its
//! repository, read afresh before each read of its entries, so a mark made
//! since the last read counts at the next, and the role of each maker is
//! read again with it (ADR-0098 decision 6, ADR-0124).

use std::collections::BTreeMap;
use std::fmt;

use herald_config::MergeQueue;
use herald_core::merging::{ChatKey, ChatMark, Enter, RuleMark};
use herald_kinds::{
    Branched, Candidate, EnterAsked, Entered, MergeReader, Methods, Plan, Proved, RuleAsked,
    TakenBack, Unpolled,
};
use herald_ports::{Actions, Boxed};
use lunarlight_http::DynHttp;

/// Whether herald keeps any of `queue`'s gestures: a chat gesture's, or a
/// rule's.
pub(crate) fn kept(queue: &MergeQueue) -> bool {
    queue
        .enter
        .iter()
        .any(|enter| matches!(enter, Enter::Chat(_) | Enter::Rule(_)))
}

/// The key of the chat gestures and rule entries `queue`'s repository
/// holds.
pub(crate) fn chat_key(queue: &MergeQueue) -> ChatKey {
    ChatKey {
        api: queue.forge.api.clone(),
        repository: queue.forge.repository.clone(),
    }
}

/// A queue's forge reader, its entries read through the chat gestures and
/// rule entries `store` keeps for `key`.
pub(crate) struct Chatting<'a, A> {
    /// The forge's reader.
    pub(crate) inner: &'a dyn MergeReader,
    /// The store keeping the chat gestures and rule entries, where one
    /// keeps records.
    pub(crate) store: Option<&'a A>,
    /// The repository's chat gestures and rule entries.
    pub(crate) key: ChatKey,
}

/// The chat gestures and the rule entries herald keeps, by pull request.
type Kept = (BTreeMap<u64, Vec<ChatMark>>, BTreeMap<u64, Vec<RuleMark>>);

impl<A> fmt::Debug for Chatting<'_, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chatting")
            .field("inner", &self.inner)
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl<A: Actions> Chatting<'_, A> {
    /// The chat gestures and rule entries kept now, by pull request, of
    /// the kinds `asked` names; none where the store keeps no records.
    async fn marks(&self, asked: EnterAsked<'_>) -> Result<Kept, Unpolled> {
        let Some(store) = self.store else {
            return Ok((BTreeMap::new(), BTreeMap::new()));
        };
        let names = |kind: fn(&Enter) -> bool| asked.enter.iter().any(kind);
        let chats = if names(|enter| matches!(enter, Enter::Chat(_))) {
            store
                .chat_marks(&self.key)
                .await
                .map(|kept| kept.map(|kept| kept.value.pulls).unwrap_or_default())
                .map_err(|error| unread("chat gestures", &error))?
        } else {
            BTreeMap::new()
        };
        let rules = if names(|enter| matches!(enter, Enter::Rule(_))) {
            store
                .rule_marks(&self.key)
                .await
                .map(|kept| kept.map(|kept| kept.value.pulls).unwrap_or_default())
                .map_err(|error| unread("rule entries", &error))?
        } else {
            BTreeMap::new()
        };
        Ok((chats, rules))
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
            let (chat, rules) = self.marks(asked).await?;
            let asked = EnterAsked {
                chat: &chat,
                rules: &rules,
                ..asked
            };
            self.inner.entered(http, branch, asked).await
        })
    }

    fn candidates<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        branch: &'a str,
        asked: RuleAsked,
    ) -> Boxed<'a, Result<Vec<Candidate>, Unpolled>> {
        self.inner.candidates(http, branch, asked)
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
            let (chat, rules) = self.marks(asked).await?;
            let asked = EnterAsked {
                chat: &chat,
                rules: &rules,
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
            let (chat, rules) = self.marks(asked).await?;
            let asked = EnterAsked {
                chat: &chat,
                rules: &rules,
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
            let (chat, rules) = self.marks(asked).await?;
            let asked = EnterAsked {
                chat: &chat,
                rules: &rules,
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

/// Why herald's record of `what` could not be read, as `error` says.
fn unread(what: &str, error: &impl fmt::Display) -> Unpolled {
    Unpolled::Unreadable(format!(
        "herald's record of the {what} could not be read: {error}"
    ))
}

#[cfg(test)]
mod tests;
