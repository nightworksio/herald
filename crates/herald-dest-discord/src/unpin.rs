use herald_chat::{Reading, Stopped, settled};
use herald_core::{Announcement, Entry, Facts, Marker, Sent, Step, status};
use herald_ports::{Answering as _, Unread};
use lunarlight_chat as chat;
use lunarlight_chat::{Account, Target};
use lunarlight_http::Http;

use crate::acts::Act;
use crate::asked::failed;
use crate::discord::Discord;
use crate::read::{id, json};
use crate::request::{channel, get, path, posted, recorded, webhook_cannot};
use crate::target::posting;

/// What Discord answers to unpinning a message no longer there.
const GONE: u16 = status::NOT_FOUND;

/// A bot unpinning what its route pinned before.
struct Unpinning<'a, H: ?Sized> {
    discord: &'a Discord,
    reading: Reading<'a, H>,
}

impl<H: Http + ?Sized> Unpinning<'_, H> {
    /// The ids of the bot's own pins in the channel `target` that carry
    /// `route`.
    async fn pinned_messages(
        &self,
        (target, account): (&Target, &Account),
        route: &Marker,
    ) -> Result<Vec<String>, Stopped> {
        let pinned = self
            .reading
            .messages(
                |before| target.pinned_messages(before),
                |response| target.read_pinned_messages(account, response),
                |_| false,
            )
            .await?;
        Ok(pinned
            .iter()
            .filter(|pin| pin.route() == Some(route.as_str()))
            .filter_map(|pin| pin.posted().id())
            .map(ToOwned::to_owned)
            .collect())
    }

    /// The ids of the bot's own pinned posts in the forum `target`, named
    /// `forum`, that carry `route`.
    async fn pinned_posts(
        &self,
        (target, account): (&Target, &Account),
        forum: &str,
        route: &Marker,
    ) -> Result<Vec<String>, Stopped> {
        let guild = self
            .reading
            .asked(
                get(self.discord, &path(&["channels", forum])?),
                |response| {
                    target
                        .read(response)
                        .map(|_| id(&json(response), "guild_id").map(ToOwned::to_owned))
                },
            )
            .await?
            .ok_or_else(|| {
                Stopped::Told(Sent::Refused(format!(
                    "Discord did not say which server the forum {forum} is in"
                )))
            })?;
        let candidates = self
            .reading
            .asked(target.pinned_posts(&guild)?, |response| {
                target.read_pinned_posts(account, response)
            })
            .await?;
        if let Some(over) = self.discord.pin_lookups.over(candidates.len()) {
            return Err(Stopped::Told(Sent::Refused(over)));
        }
        let mut pins = Vec::new();
        for candidate in &candidates {
            let post = candidate.posted();
            let found = self
                .reading
                .asked(target.message(post)?, |response| {
                    target.read_message(account, post, response)
                })
                .await?;
            pins.extend(
                found
                    .filter(|found| found.route() == Some(route.as_str()))
                    .and_then(|_| post.id())
                    .map(ToOwned::to_owned),
            );
        }
        Ok(pins)
    }

    /// Unpins the route's earlier pins, as [`unpinned`] does.
    async fn unpin(&self, announcement: &Announcement, entry: &Entry) -> Result<Sent, Stopped> {
        if self.discord.credential.bot().is_none() {
            return Err(webhook_cannot("unpin").into());
        }
        let channel = channel(self.discord)?;
        let current = posted(entry)?;
        recorded(current)?;
        let target = posting(self.discord)?;
        let stale = if let Some(remembered) = &announcement.replaces {
            vec![remembered.clone()]
        } else {
            let account = self.reading.account(&target).await?;
            let (read, route) = ((&target, &account), &announcement.marks.route);
            if self.discord.route.forum {
                self.pinned_posts(read, channel, route).await?
            } else {
                self.pinned_messages(read, route).await?
            }
        };
        let act = Act::of(self.discord, &Step::Unpin, entry);
        for message in stale.iter().filter(|message| *message != current) {
            let request = target.unpin(&recorded(message)?)?;
            let response = self.reading.http.answer(request).await?;
            if response.status == GONE {
                continue;
            }
            target
                .read_act(chat::Act::Unpin, &response)
                .map_err(|error| Stopped::Told(failed(&error, act, self.discord.waits)))?;
        }
        Ok(Sent::Landed(Facts::default()))
    }
}

/// Unpins the route's earlier pins: the one the store remembers, or else
/// each of the bot's own pins carrying the route's marker. The
/// announcement's own pin stays.
pub(crate) async fn unpinned<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    announcement: &Announcement,
    entry: &Entry,
) -> Result<Sent, Unread> {
    let unpinning = Unpinning {
        discord,
        reading: discord.reading(http),
    };
    settled(unpinning.unpin(announcement, entry).await)
}
