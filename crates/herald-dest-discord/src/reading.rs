//! What a bot reads of its channel before it posts, pins or keeps house: who
//! it is, and each listing Discord answers.

use herald_core::Sent;
use herald_ports::{Answering as _, MarkersError, Unread};
use lunarlight_chat::{Account, Error, Kind, Target};
use lunarlight_http::{Http, Request, Response};

use crate::asked::failed;
use crate::discord::Discord;
use crate::request::Untaken;

/// What is said where Discord names no user for the bot's token.
const UNNAMED: &str = "Discord did not say which user the bot is";

/// Why a read stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// Discord answered with a wait or a refusal, or was not asked.
    Told(Sent),
    /// Discord did not answer.
    Unread(Unread),
}

impl From<Untaken> for Stopped {
    fn from(untaken: Untaken) -> Self {
        Self::Told(Sent::Refused(untaken.to_string()))
    }
}

impl From<Error> for Stopped {
    fn from(error: Error) -> Self {
        Untaken::from(error).into()
    }
}

impl From<herald_core::Declined> for Stopped {
    fn from(declined: herald_core::Declined) -> Self {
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

/// A bot reading through `http`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reading<'a, H: ?Sized> {
    pub(crate) discord: &'a Discord,
    pub(crate) http: &'a H,
}

impl<H: Http + ?Sized> Reading<'_, H> {
    /// What `read` makes of Discord's answer to `request`.
    pub(crate) async fn asked<T>(
        &self,
        request: Request,
        read: impl FnOnce(&Response) -> Result<T, Error>,
    ) -> Result<T, Stopped> {
        let response = self.http.answer(request).await?;
        read(&response).map_err(|error| Stopped::Told(failed(&error, None, self.discord.waits)))
    }

    /// Whom the bot's token names, asked through `target` once and kept.
    pub(crate) async fn account(&self, target: &Target) -> Result<Account, Stopped> {
        if let Some(account) = self.discord.bot.get() {
            return Ok(account.clone());
        }
        let account = self
            .asked(target.whoami()?, |response| {
                match target.read_whoami(response) {
                    Err(error) if error.reason() == Kind::BadId => Ok(None),
                    read => read.map(Some),
                }
            })
            .await?
            .ok_or_else(|| Stopped::Told(Sent::Refused(UNNAMED.to_owned())))?;
        Ok(self.discord.bot.learn(account).clone())
    }
}
