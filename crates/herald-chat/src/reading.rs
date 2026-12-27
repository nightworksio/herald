//! What a bot reads of its channel before it posts, pins or keeps house: who
//! it is, and each listing its vendor answers.

use std::fmt;

use herald_core::{Declined, Sent, Waits};
use herald_ports::{Answering as _, Learned, MarkersError, Unread};
use lunarlight_chat::{Account, Cursor, Error, Found, Kind, Page, Target};
use lunarlight_http::{Http, IdempotencyKeyError, Request, Response};

use crate::answered::{refusal, sent};

/// Why a step's request is not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untaken {
    /// Herald declines the step.
    Declined(Declined),
    /// The request cannot be written, for the reason given.
    Unwritten(String),
}

impl From<Declined> for Untaken {
    fn from(declined: Declined) -> Self {
        Self::Declined(declined)
    }
}

impl From<Error> for Untaken {
    fn from(error: Error) -> Self {
        Self::Unwritten(refusal(&error))
    }
}

impl From<IdempotencyKeyError> for Untaken {
    fn from(error: IdempotencyKeyError) -> Self {
        Self::Unwritten(error.to_string())
    }
}

impl From<serde_json::Error> for Untaken {
    fn from(error: serde_json::Error) -> Self {
        Self::Unwritten(error.to_string())
    }
}

impl From<Untaken> for Sent {
    fn from(untaken: Untaken) -> Self {
        Self::Refused(untaken.to_string())
    }
}

impl fmt::Display for Untaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Declined(declined) => declined.fmt(f),
            Self::Unwritten(why) => f.write_str(why),
        }
    }
}

/// Why a step of several requests stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stopped {
    /// The vendor answered with a wait or a refusal, or was not asked.
    Told(Sent),
    /// The vendor did not answer.
    Unread(Unread),
}

impl From<Untaken> for Stopped {
    fn from(untaken: Untaken) -> Self {
        Self::Told(untaken.into())
    }
}

impl From<Error> for Stopped {
    fn from(error: Error) -> Self {
        Untaken::from(error).into()
    }
}

impl From<Declined> for Stopped {
    fn from(declined: Declined) -> Self {
        Untaken::from(declined).into()
    }
}

impl From<Unread> for Stopped {
    fn from(unread: Unread) -> Self {
        Self::Unread(unread)
    }
}

impl From<Stopped> for MarkersError {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Told(sent) => Self::unlanded(sent),
            Stopped::Unread(unread) => unread.into(),
        }
    }
}

/// What a step of several requests did, `taken` to its end or stopped.
///
/// # Errors
///
/// Where the vendor did not answer one of its requests.
pub fn settled(taken: Result<Sent, Stopped>) -> Result<Sent, Unread> {
    match taken {
        Ok(sent) | Err(Stopped::Told(sent)) => Ok(sent),
        Err(Stopped::Unread(unread)) => Err(unread),
    }
}

/// One page of a listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The bot's own messages it holds.
    pub found: Vec<Found>,
    /// Where the next page begins, where there is one.
    pub next: Option<Cursor>,
}

impl From<Page> for Listed {
    fn from(page: Page) -> Self {
        Self {
            found: page.found().to_vec(),
            next: page.next().cloned(),
        }
    }
}

/// A bot reading through `http`.
#[derive(Debug)]
pub struct Reading<'a, H: ?Sized> {
    /// What each request is sent through.
    pub http: &'a H,
    /// How long it waits where the vendor names no wait.
    pub waits: Waits,
    /// How many pages of a listing, as the vendor sends them, it reads.
    pub pages: usize,
    /// Whom the bot's token names, once it was asked.
    pub account: &'a Learned<Account>,
    /// What is said where the vendor names no account for the token.
    pub unnamed: &'static str,
}

impl<H: Http + ?Sized> Reading<'_, H> {
    /// What `read` makes of the vendor's answer to `request`.
    ///
    /// # Errors
    ///
    /// Where the vendor did not answer, or `read` finds a wait or a refusal
    /// in what it answered.
    pub async fn asked<T>(
        &self,
        request: Request,
        read: impl FnOnce(&Response) -> Result<T, Error>,
    ) -> Result<T, Stopped> {
        let response = self.http.answer(request).await?;
        read(&response).map_err(|error| Stopped::Told(sent(Err(error), self.waits)))
    }

    /// Whom the bot's token names, asked through `target` once and kept.
    ///
    /// # Errors
    ///
    /// As [`asked`](Self::asked), and where the vendor names no account.
    pub async fn account(&self, target: &Target) -> Result<Account, Stopped> {
        if let Some(account) = self.account.get() {
            return Ok(account.clone());
        }
        let account = self
            .asked(target.whoami()?, |response| {
                match target.read_whoami(response) {
                    Err(error) if error.reason() == Kind::BadId => Ok(None),
                    read => read.map(|account| account.id().is_some().then_some(account)),
                }
            })
            .await?
            .ok_or_else(|| Stopped::Told(Sent::Refused(self.unnamed.to_owned())))?;
        Ok(self.account.learn(account).clone())
    }

    /// The messages of the listing `list` asks for page by page and `read`
    /// reads, until a page holds one `sought`, or none is left.
    ///
    /// # Errors
    ///
    /// As [`asked`](Self::asked), and where `list` writes no request.
    pub async fn messages<L: Into<Listed>>(
        &self,
        list: impl Fn(Option<&Cursor>) -> Result<Request, Error>,
        read: impl Fn(&Response) -> Result<L, Error>,
        sought: impl Fn(&Found) -> bool,
    ) -> Result<Vec<Found>, Stopped> {
        let mut messages = Vec::new();
        let mut from = None;
        for _ in 0..self.pages {
            let page = self.asked(list(from.as_ref())?, &read).await?;
            let Listed { found, next } = page.into();
            from = next.filter(|_| !found.iter().any(&sought));
            messages.extend(found);
            if from.is_none() {
                break;
            }
        }
        Ok(messages)
    }
}

#[cfg(test)]
mod tests;
