use herald_core::{Entry, Facts, Key, Marker, Step};
use herald_ports::{MarkedThread, Markers, MarkersError};
use lunarlight_chat::{Account, Cursor, Found, Page, Target};
use lunarlight_http::{Http, Request, Response};

use crate::discord::Discord;
use crate::reading::{Reading, Stopped};
use crate::request::{channel, threaded, webhook_cannot};
use crate::target::placed;

/// A Discord channel read back for the markers herald's own posts carry
/// (ADR-0005, ADR-0011).
#[derive(Debug)]
pub struct DiscordMarkers<'a, H> {
    discord: &'a Discord,
    http: H,
}

impl<'a, H: Http> DiscordMarkers<'a, H> {
    /// The markers in the channel `discord` posts to, read through `http`.
    #[must_use]
    pub fn new(discord: &'a Discord, http: H) -> Self {
        Self { discord, http }
    }

    fn reading(&self) -> Reading<'_, H> {
        Reading {
            discord: self.discord,
            http: &self.http,
        }
    }

    /// The channel read back, where a bot reads one, and who the bot is.
    async fn channel(&self) -> Result<(Target, Account), Stopped> {
        let token = self
            .discord
            .credential
            .bot()
            .ok_or(webhook_cannot("read a channel's messages"))?;
        let target = placed(self.discord, token, channel(self.discord)?)?;
        let account = self.reading().account(&target).await?;
        Ok((target, account))
    }

    /// The bot's own messages of the listing `list` asks for page by page
    /// and `read` reads, newest first, until a page holds one `sought`, or
    /// none is left.
    async fn messages(
        &self,
        list: impl Fn(Option<&Cursor>) -> Result<Request, lunarlight_chat::Error>,
        read: impl Fn(&Response) -> Result<Page, lunarlight_chat::Error>,
        sought: impl Fn(&Found) -> bool,
    ) -> Result<Vec<Found>, Stopped> {
        let mut own = Vec::new();
        let mut before: Option<Cursor> = None;
        for _ in 0..self.discord.read_back.get() {
            let page = self.reading().asked(list(before.as_ref())?, &read).await?;
            own.extend_from_slice(page.found());
            before = page
                .next()
                .filter(|_| !page.found().iter().any(&sought))
                .cloned();
            if before.is_none() {
                break;
            }
        }
        Ok(own)
    }

    /// The post marked `marker` in the channel, and how many messages the
    /// bot posted in the thread opened from it, where one was.
    async fn marked(&self, marker: &Marker) -> Result<Option<(Found, usize)>, Stopped> {
        let (target, account) = self.channel().await?;
        let carries = |found: &Found| found.marker() == Some(marker.as_str());
        let post = self
            .messages(
                |before| target.history(&account, before),
                |response| target.read_history(&account, response),
                carries,
            )
            .await?
            .into_iter()
            .find(carries);
        let Some(post) = post else {
            return Ok(None);
        };
        let Some(thread) = post.thread() else {
            return Ok(Some((post, 0)));
        };
        let thread = threaded(thread.id())?;
        let chunks = self
            .messages(
                |before| target.replies(&account, &thread, before),
                |response| target.read_replies(&account, &thread, response),
                |_| false,
            )
            .await?
            .iter()
            .filter(|reply| !reply.system())
            .count();
        Ok(Some((post, chunks)))
    }

    /// The threads opened from the bot's own posts marked with `route`.
    async fn threaded(&self, route: &Marker) -> Result<Vec<MarkedThread>, Stopped> {
        let (target, account) = self.channel().await?;
        let posts = self
            .messages(
                |before| target.history(&account, before),
                |response| target.read_history(&account, response),
                |_| false,
            )
            .await?;
        Ok(posts
            .iter()
            .filter(|post| post.route() == Some(route.as_str()))
            .filter_map(marked_thread)
            .collect())
    }
}

/// The thread opened from `post`, as the post describes it: opened when
/// Discord says, or else when the post was made.
fn marked_thread(post: &Found) -> Option<MarkedThread> {
    let thread = post.thread()?;
    Some(MarkedThread {
        thread: thread.id().to_owned(),
        opened: thread.opened()?,
        archived: thread.archived(),
        locked: thread.locked(),
    })
}

impl<H: Http> Markers for DiscordMarkers<'_, H> {
    async fn threads(&self, route: &Marker) -> Result<Vec<MarkedThread>, MarkersError> {
        Ok(self.threaded(route).await?)
    }

    async fn entry(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, MarkersError> {
        let Some((post, chunks)) = self.marked(marker).await? else {
            return Ok(None);
        };
        let posted = Facts {
            message: post.posted().id().map(ToOwned::to_owned),
            ..Facts::default()
        };
        let mut entry = Entry::new(*key).landed(Step::Post, posted.clone());
        if post.crossposted() == Some(true) {
            entry = entry.landed(Step::Crosspost, posted);
        }
        if post.pinned() == Some(true) {
            entry = entry
                .landed(Step::Pin, Facts::default())
                .landed(Step::Unpin, Facts::default());
        }
        let Some(thread) = post.thread() else {
            return Ok(Some(entry));
        };
        let threaded = Facts {
            thread: Some(thread.id().to_owned()),
            ..Facts::default()
        };
        entry = entry.landed(Step::OpenThread, threaded.clone());
        let chunks = 1..=u32::try_from(chunks).unwrap_or(u32::MAX);
        Ok(Some(chunks.fold(entry, |entry, index| {
            entry.landed(Step::Chunk(index), threaded.clone())
        })))
    }
}
