use std::fmt;

use herald_chat::{Cuts, sent};
use herald_core::{
    Announcement, Bullet, ChatProfile, Entry, Escape, Features, Heading, Limits, Links, Markup,
    Measure, MentionRoom, MentionStyle, Pins, Profile, Sent, Step, Symbols, Threads, Waits,
};
use herald_ports::{Answering as _, Base, Unread};
use jiff::Timestamp;
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;
use lunarlight_url::Url;

use crate::bot::Bot;
use crate::request;

/// Card Markdown, as an Adaptive Card's text block reads it in Teams: text
/// escaped by backslashes, each link shown under its own target, a heading
/// written bold, code as plain text, no strike and no HTML (ADR-0093;
/// <https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/cards-format>).
pub const MARKUP: Markup = Markup {
    chat: ChatProfile::new(Escape::Backslash, Links::Shown)
        .heading(Heading::Wrapped("**"))
        .emphasis("_")
        .strong("**")
        .targets_as_written(),
    bullet: Bullet::Fixed,
};

/// The most bytes a message to a Workflows webhook holds: 28 KB, read as
/// thousands of bytes, the smaller reading
/// (<https://learn.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook>).
pub const MESSAGE: usize = 28_000;

/// The longest title, in bytes.
const TITLE: usize = 1_000;

/// The longest text of a webhook's card, in bytes: room for its escapes to
/// grow threefold as JSON writes them, beside its title, envelope and
/// buttons, within [`MESSAGE`]. A text that grows further is cut shorter.
const TEXT: usize = 8_000;

/// The longest text of a bot's card, in bytes: room for its escapes to
/// grow threefold as JSON writes them and twofold again as UTF-16 counts
/// them, beside its title, envelope and buttons, within
/// [`crate::BOT_MESSAGE`]. A text that grows further is cut shorter.
const BOT_TEXT: usize = 10_000;

/// The platform, as herald names it.
pub(crate) const TEAMS: &str = "Microsoft Teams";

/// Why herald cannot check who may read where a Teams route posts.
pub const UNCHECKED: &str = "herald cannot ask Microsoft Teams who may read the channel or chat a route posts to; say vouch_unchecked = true on the route where only those meant to may read it";

/// Why a webhook's URL does not take a request.
pub(crate) fn unaddressed(webhook: &Secret<String>) -> String {
    format!(
        "the secret {} holds no HTTPS URL; give it the URL the workflow's trigger, \"When a Teams webhook request is received\", shows",
        webhook.name().unwrap_or_default()
    )
}

/// How a destination posts: through a Workflows webhook, its URL and the
/// URL's HTTPS origin, or as a bot.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Way {
    Webhook {
        webhook: Secret<String>,
        origin: Option<String>,
        cuts: Cuts,
    },
    Bot(Box<Bot>),
}

/// One Microsoft Teams destination, for one route. Its debug form names
/// its secrets alone, never the origin read from a webhook's URL.
#[derive(Clone, PartialEq, Eq)]
pub struct Teams {
    pub(crate) way: Way,
    pub(crate) waits: Waits,
    symbols: Symbols,
}

impl fmt::Debug for Teams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Teams");
        match &self.way {
            Way::Webhook { webhook, .. } => shown.field("webhook", webhook),
            Way::Bot(bot) => shown.field("bot", bot),
        };
        shown.field("waits", &self.waits).finish_non_exhaustive()
    }
}

impl Teams {
    /// The destination posting through the Workflows webhook whose URL
    /// `webhook` holds.
    #[must_use]
    pub fn new(webhook: Secret<String>) -> Self {
        let origin = Url::parse(webhook.expose())
            .ok()
            .filter(|url| url.scheme() == "https" && url.host_str().is_some())
            .map(|url| url.origin().to_string());
        Self {
            way: Way::Webhook {
                webhook,
                origin,
                cuts: Cuts::default(),
            },
            waits: Waits::DEFAULT,
            symbols: Symbols::DEFAULT,
        }
    }

    /// The destination posting as `bot`.
    #[must_use]
    pub fn bot(bot: Bot) -> Self {
        Self {
            way: Way::Bot(Box::new(bot)),
            waits: Waits::DEFAULT,
            symbols: Symbols::DEFAULT,
        }
    }

    /// The destination, waiting `waits` where Teams names no wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// The destination, writing `symbols` where card Markdown has no markup
    /// of its own.
    #[must_use]
    pub fn spelling(self, symbols: Symbols) -> Self {
        Self { symbols, ..self }
    }

    /// What its `Http` may reach: the HTTPS origin of its webhook's URL
    /// alone, or nothing where the secret holds no such URL; a bot's
    /// sign-in service and service URL (ADR-0007).
    #[must_use]
    pub fn base(&self) -> Base<'_> {
        match &self.way {
            Way::Webhook { origin, .. } => origin.as_deref().map_or(Base::Among(&[]), Base::At),
            Way::Bot(bot) => Base::Among(bot.bases()),
        }
    }

    /// What it can do.
    #[must_use]
    pub fn profile(&self) -> Profile {
        Profile {
            symbols: self.symbols,
            ..match &self.way {
                Way::Webhook { .. } => profile(),
                Way::Bot(bot) => bot_profile(bot.threads()),
            }
        }
    }

    /// How many messages it sends `announcement` in: those Lunarlight cuts
    /// its Markdown into, then, of a bot, one for each list of members
    /// mentioned after them; one where it cannot be cut, whose post then
    /// says why.
    pub(crate) fn parts(&self, announcement: &Announcement) -> u32 {
        let profile = self.profile();
        let (thread, after) = match &self.way {
            Way::Webhook { cuts, .. } => (request::thread(cuts, announcement, &profile), 0),
            Way::Bot(bot) => (
                bot.thread(announcement, &profile),
                announcement.mentioned_after.len(),
            ),
        };
        thread.map_or(1, |thread| {
            u32::try_from(thread.len().saturating_add(after)).unwrap_or(u32::MAX)
        })
    }

    /// Sends `step` of `announcement`, whose earlier steps `entry` holds,
    /// at `now`, and reads Teams' answer.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (step, announcement, entry): (&Step, &Announcement, &Entry),
        now: Timestamp,
    ) -> Result<Sent, Unread> {
        let profile = self.profile();
        match &self.way {
            Way::Webhook { webhook, cuts, .. } => {
                let written = request::request((webhook, cuts), (step, announcement), &profile)
                    .and_then(|request| Ok((request, request::target(&profile)?)));
                match written {
                    Ok((request, target)) => {
                        let answer = http.answer(request).await?;
                        Ok(sent(target.read(&answer), self.waits))
                    }
                    Err(refusal) => Ok(Sent::Refused(refusal)),
                }
            }
            Way::Bot(bot) => {
                bot.send(
                    http,
                    (step, announcement, entry),
                    &profile,
                    (now, self.waits),
                )
                .await
            }
        }
    }
}

/// A Teams profile of `text` bytes a card and these `features`.
const fn profiled(text: usize, features: Features) -> Profile {
    Profile {
        markup: MARKUP,
        measure: Measure::Bytes,
        limits: Limits {
            title: TITLE,
            text,
            followup: text,
            thread_name: TITLE,
        },
        features,
        symbols: Symbols::DEFAULT,
    }
}

/// What a Microsoft Teams destination can do through a Workflows webhook:
/// post, and nothing more.
#[must_use]
pub const fn profile() -> Profile {
    profiled(
        TEXT,
        Features {
            threads: Threads::None,
            crosspost: false,
            pins: Pins::None,
            reads_back: false,
            edits: false,
            mentions: MentionStyle::None,
            people: false,
            interactions: false,
        },
    )
}

/// The bytes a bot's card keeps for the mentions of its announcement: room
/// beside its title, text, envelope and buttons within
/// [`crate::BOT_MESSAGE`] as UTF-16 counts it.
const MENTIONS_FIRST: usize = 3_000;

/// The bytes of mentions a card holding mentions alone takes: within
/// [`crate::BOT_MESSAGE`], beside its envelope, as UTF-16 counts it.
const MENTIONS_REST: usize = 30_000;

/// The bytes a mention writes beyond its member's id: its label in its text,
/// its entity's text and its entity's name, each at most
/// [`herald_core::Phrase::MENTIONED`] characters of four bytes and a number
/// of four digits, and its entity's JSON.
const MENTION_OVERHEAD: usize = 3 * (herald_core::Phrase::MENTIONED * 4 + 5 + 9) + 64;

/// How many mentions a bot's cards hold.
const MENTION_ROOM: MentionRoom = MentionRoom {
    first: MENTIONS_FIRST,
    rest: MENTIONS_REST,
    copies: 1,
    overhead: MENTION_OVERHEAD,
};

/// What a Microsoft Teams bot can do: post, edit and delete its posts,
/// mention the members subscribed, take commands, and, where its route says
/// `threads = true`, reply in their threads.
#[must_use]
pub const fn bot_profile(threads: bool) -> Profile {
    profiled(
        BOT_TEXT,
        Features {
            threads: if threads {
                Threads::Replies
            } else {
                Threads::None
            },
            crosspost: false,
            pins: Pins::None,
            reads_back: false,
            edits: true,
            mentions: MentionStyle::Users(MENTION_ROOM),
            people: true,
            interactions: true,
        },
    )
}
