use herald_chat::{Cuts, Reading, Untaken};
use herald_core::{
    Announcement, Bullet, ChatProfile, Chore, Delivery, Entry, Escape, Facts, Features, Fences,
    Heading, Limits, Links, Markup, Measure, MentionStyle, PinLookups, Pins, Profile, ReadBack,
    Sent, Step, Symbols, Threads, Waits, Wording,
};
use herald_ports::{Answering as _, Credential, Learned, Unread};
use lunarlight_chat::Account;
use lunarlight_http::{Http, Request};

use crate::acts::Act;
use crate::asked::{Announcing, chores, failed};
use crate::interact::MESSAGE;
use crate::look::Look;
use crate::options::RouteOptions;
use crate::post::thread;
use crate::unpin::unpinned;

/// What is said where Discord names no user for the bot's token.
const UNNAMED: &str = "Discord did not say which user the bot is";

/// Discord's Markdown: punctuation escaped, links bracketed, headings hashed.
pub const MARKUP: Markup = Markup {
    chat: ChatProfile::new(Escape::Backslash, Links::Bracketed)
        .heading(Heading::Hashes(3))
        .emphasis("*")
        .strong("**")
        .strike("~~")
        .fences(Fences::Labelled),
    bullet: Bullet::Fixed,
};

/// The API herald speaks, at the version it was written against.
pub(crate) const API: &str = "https://discord.com/api/v10";
/// The platform, as herald names it.
pub(crate) const DISCORD: &str = "Discord";

/// One Discord destination, for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discord {
    pub(crate) api: String,
    pub(crate) credential: Credential,
    pub(crate) route: RouteOptions,
    pub(crate) read_back: ReadBack,
    pub(crate) pin_lookups: PinLookups,
    pub(crate) look: Look,
    pub(crate) wording: Wording,
    pub(crate) waits: Waits,
    pub(crate) bot: Learned<Account>,
    pub(crate) symbols: Symbols,
    pub(crate) cuts: Cuts,
}

impl Discord {
    /// The destination reached with `credential`, for a route whose Discord
    /// options are `route`, at `api` or Discord's own API.
    #[must_use]
    pub fn new(credential: Credential, route: RouteOptions, api: Option<&str>) -> Self {
        Self {
            api: api.unwrap_or(API).trim_end_matches('/').to_owned(),
            credential,
            route,
            read_back: ReadBack::DEFAULT,
            pin_lookups: PinLookups::DEFAULT,
            look: Look::DEFAULT,
            wording: Wording::default(),
            waits: Waits::DEFAULT,
            bot: Learned::new(),
            symbols: Symbols::DEFAULT,
            cuts: Cuts::default(),
        }
    }

    /// The destination, waiting `waits` where Discord names no wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// The destination, reading back `read_back` pages of its own posts.
    #[must_use]
    pub fn reading_back(self, read_back: ReadBack) -> Self {
        Self { read_back, ..self }
    }

    /// The destination, looking up at most `pin_lookups` pins as it finds a
    /// route's earlier pins.
    #[must_use]
    pub fn looking_up(self, pin_lookups: PinLookups) -> Self {
        Self {
            pin_lookups,
            ..self
        }
    }

    /// The destination, its posts' buttons labelled as `wording` words
    /// them.
    #[must_use]
    pub fn worded(self, wording: Wording) -> Self {
        Self { wording, ..self }
    }

    /// The destination, its posts looking as `look` says.
    #[must_use]
    pub fn looking(self, look: Look) -> Self {
        Self { look, ..self }
    }

    /// The destination, writing `symbols` where Discord's Markdown has no
    /// markup of its own.
    #[must_use]
    pub fn spelling(self, symbols: Symbols) -> Self {
        Self { symbols, ..self }
    }

    /// The base URL of the API it reaches, the only origin its `Http` may
    /// reach (ADR-0007).
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// What the destination can do, as the core plans with it.
    #[must_use]
    pub fn profile(&self) -> Profile {
        Profile {
            symbols: self.symbols,
            ..profile(self.credential.bot().is_some(), self.route.forum)
        }
    }

    /// How many messages it sends `announcement` in, delivered as
    /// `delivery` says: those Lunarlight cuts its Markdown and its mentions
    /// into; one where it cannot be cut, whose post then says why.
    pub(crate) fn parts(&self, announcement: &Announcement, delivery: &Delivery) -> u32 {
        thread(self, announcement, delivery)
            .map_or(1, |thread| u32::try_from(thread.len()).unwrap_or(u32::MAX))
    }

    /// The request for `step` of `announcement`, given what `entry` says
    /// already landed.
    ///
    /// # Errors
    ///
    /// When this destination cannot take the step, or an earlier step it
    /// needs has not landed.
    pub fn request(
        &self,
        step_to_take: &Step,
        announcement: &Announcement,
        delivery: &Delivery,
        entry: &Entry,
    ) -> Result<Request, Untaken> {
        self.announcing(announcement, delivery, entry)
            .asked(step_to_take)
            .map(|asked| asked.request)
    }

    const fn announcing<'a>(
        &'a self,
        announcement: &'a Announcement,
        delivery: &'a Delivery,
        entry: &'a Entry,
    ) -> Announcing<'a> {
        Announcing {
            discord: self,
            announcement,
            delivery,
            entry,
        }
    }

    /// Sends `step` of `announcement` and reads Discord's answer.
    ///
    /// # Errors
    ///
    /// When the request got no response at all.
    pub async fn send<H: Http + ?Sized>(
        &self,
        http: &H,
        step_to_take: &Step,
        announcement: &Announcement,
        delivery: &Delivery,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        if *step_to_take == Step::Unpin {
            return unpinned(self, http, announcement, entry).await;
        }
        let announcing = self.announcing(announcement, delivery, entry);
        let asked = match announcing.asked(step_to_take) {
            Ok(asked) => asked,
            Err(untaken) => return Ok(Sent::Refused(untaken.to_string())),
        };
        let act = Act::of(self, step_to_take, entry);
        let response = http.answer(asked.request.clone()).await?;
        Ok(asked.read((step_to_take, act), &response, self.waits))
    }

    /// Does `housekeeping` to the thread `thread`. A lock unarchives the
    /// thread to lock it, as Discord changes no archived thread otherwise, and
    /// archives it again.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn housekeep<H: Http + ?Sized>(
        &self,
        http: &H,
        housekeeping: Chore,
        thread: &str,
    ) -> Result<Sent, Unread> {
        let (target, act, requests) = match chores(self, housekeeping, thread) {
            Ok(chores) => chores,
            Err(untaken) => return Ok(Sent::Refused(untaken.to_string())),
        };
        for request in requests {
            if let Err(error) = target.read_act(act, &http.answer(request).await?) {
                return Ok(failed(&error, Some(Act::chore(housekeeping)), self.waits));
            }
        }
        Ok(Sent::Landed(Facts::default()))
    }

    /// The bot reading its channel through `http`.
    pub(crate) fn reading<'a, H: ?Sized>(&'a self, http: &'a H) -> Reading<'a, H> {
        Reading {
            http,
            waits: self.waits,
            pages: self.read_back.get(),
            account: &self.bot,
            unnamed: UNNAMED,
        }
    }
}

/// What a Discord destination can do: as a bot or through a webhook, into a
/// forum or a channel.
#[must_use]
pub fn profile(bot: bool, forum: bool) -> Profile {
    Profile {
        markup: MARKUP,
        measure: Measure::Chars,
        limits: Limits {
            title: 256,
            text: 4096,
            followup: MESSAGE,
            thread_name: 100,
        },
        features: Features {
            threads: if bot {
                Threads::FromMessage
            } else {
                Threads::None
            },
            crosspost: bot,
            pins: match (bot, forum) {
                (false, _) => Pins::None,
                (true, false) => Pins::Many,
                (true, true) => Pins::One,
            },
            reads_back: bot && !forum,
            edits: true,
            mentions: MentionStyle::Roles,
            people: true,
            interactions: bot,
        },
        symbols: Symbols::DEFAULT,
    }
}
