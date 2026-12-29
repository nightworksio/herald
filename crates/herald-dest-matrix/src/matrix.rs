use herald_chat::{Cuts, Reading, Stopped, Untaken, acted, settled};
use herald_core::{
    Announcement, Entry, Facts, Features, Limits, Markup, Measure, MentionRoom, MentionStyle,
    PinLookups, Pins, Profile, ReadBack, Sent, Step, Symbols, Threads, Waits, Wording,
};
use herald_ports::{Answering as _, Learned, Unread};
use lunarlight_chat::{Account, Act, PAGE_EVENTS, PAGE_MESSAGES, Target};
use lunarlight_http::{Http, Request};
use lunarlight_secret::Secret;

use crate::asked::{Announcing, landed, posted};
use crate::options::RouteOptions;
use crate::pins::Pinning;
use crate::post::thread;
use crate::read::UNNAMED;
use crate::target::placed;

/// The platform, as herald names it.
pub(crate) const MATRIX: &str = "Matrix";

/// Where a mention and a permalink lead, as Matrix clients read them.
pub(crate) const MATRIX_TO: &str = "https://matrix.to/";

/// Matrix's HTML beside a plain body, its `matrix.to` pills never linked.
pub const MARKUP: Markup = Markup {
    chat: Markup::HTML.chat.mentions(&[MATRIX_TO]),
    ..Markup::HTML
};

/// The longest title and thread name, in bytes.
const TITLE: usize = 256;
/// The longest text of one message, in bytes. A message carries its text
/// twice, as its body and its HTML, within an event's 65,536 bytes.
const TEXT: usize = 16_384;

/// How many of the pages a homeserver is asked for hold as many events as a
/// page of another chat holds messages, which is what `read_back` counts.
const SENT_PAGES: usize = PAGE_MESSAGES.div_ceil(PAGE_EVENTS);

/// The most bytes an event holds.
const EVENT: usize = 65_536;
/// The bytes an announcement keeps beside its text and its mentions: its
/// title and link, each written twice, its markers and the event's own keys.
const KEPT: usize = 8_192;
/// The most bytes herald writes of an event's content itself.
pub(crate) const CONTENT: usize = EVENT - KEPT;
/// The mentions an event holds. The announcement keeps what its text, written
/// twice, and `KEPT` leave; each message after it all but `KEPT`. A mention
/// writes its user id four times: in the body, twice in its pill, and in
/// `m.mentions`.
const MENTION_ROOM: MentionRoom = MentionRoom {
    first: EVENT - 2 * TEXT - KEPT,
    rest: CONTENT,
    copies: 4,
    overhead: 64,
};

/// One Matrix destination, for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matrix {
    pub(crate) homeserver: String,
    pub(crate) token: Secret<String>,
    pub(crate) route: RouteOptions,
    pub(crate) read_back: ReadBack,
    pub(crate) pin_lookups: PinLookups,
    pub(crate) waits: Waits,
    pub(crate) account: Learned<Account>,
    pub(crate) symbols: Symbols,
    pub(crate) cuts: Cuts,
    pub(crate) commanding: Option<Commanding>,
}

/// How a destination's members give commands: the prefix each starts with,
/// and the wording herald tells them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Commanding {
    pub(crate) prefix: String,
    pub(crate) wording: Wording,
}

impl Matrix {
    /// The bot account whose access token is `token`, on the homeserver at
    /// `homeserver`, for a route whose Matrix options are `route`.
    #[must_use]
    pub fn new(homeserver: &str, token: Secret<String>, route: RouteOptions) -> Self {
        Self {
            homeserver: homeserver.trim_end_matches('/').to_owned(),
            token,
            route,
            read_back: ReadBack::DEFAULT,
            pin_lookups: PinLookups::DEFAULT,
            waits: Waits::DEFAULT,
            account: Learned::new(),
            symbols: Symbols::DEFAULT,
            cuts: Cuts::default(),
            commanding: None,
        }
    }

    /// The destination, its posts naming the commands, each starting with
    /// `prefix` and told as `wording` words it, that press the buttons they
    /// offer.
    #[must_use]
    pub fn commanding(self, prefix: &str, wording: Wording) -> Self {
        Self {
            commanding: Some(Commanding {
                prefix: prefix.to_owned(),
                wording,
            }),
            ..self
        }
    }

    /// The destination, its posts writing `symbols` where its markup has
    /// none.
    #[must_use]
    pub fn spelling(self, symbols: Symbols) -> Self {
        Self { symbols, ..self }
    }

    /// The destination, waiting `waits` where the homeserver names no
    /// wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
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

    /// The destination, reading back `read_back` pages of its own posts.
    #[must_use]
    pub fn reading_back(self, read_back: ReadBack) -> Self {
        Self { read_back, ..self }
    }

    /// The base URL of the homeserver it reaches, the only origin its
    /// `Http` may reach (ADR-0007).
    #[must_use]
    pub fn api(&self) -> &str {
        &self.homeserver
    }

    /// What the destination can do, as the core plans with it.
    #[must_use]
    pub fn profile(&self) -> Profile {
        Profile {
            symbols: self.symbols,
            ..profile()
        }
    }

    /// How many messages it sends `announcement` in: those Lunarlight cuts
    /// its Markdown into, one where it cannot be cut, whose post then says
    /// why, and those mentioning whom its first has no room for.
    pub(crate) fn parts(&self, announcement: &Announcement) -> u32 {
        let cut = placed(self)
            .and_then(|target| thread(self, &target, announcement))
            .map_or(1, |thread| thread.len());
        let messages = cut.saturating_add(announcement.mentioned_after.len());
        u32::try_from(messages).unwrap_or(u32::MAX)
    }

    /// The request for `step` of `announcement`, given what `entry` says
    /// already landed. A pin and an unpin are each read, then written, by
    /// [`Matrix::send`].
    ///
    /// # Errors
    ///
    /// When Matrix cannot take the step, or an earlier step it needs has not
    /// landed.
    pub fn request(
        &self,
        step_to_take: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Request, Untaken> {
        Announcing {
            matrix: self,
            target: &placed(self)?,
            announcement,
            entry,
        }
        .asked(step_to_take)
    }

    /// Sends `step` of `announcement` and reads the homeserver's answer.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send<H: Http + ?Sized>(
        &self,
        http: &H,
        step_to_take: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        settled(self.taken(http, step_to_take, announcement, entry).await)
    }

    async fn taken<H: Http + ?Sized>(
        &self,
        http: &H,
        step: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Stopped> {
        let target = placed(self)?;
        let pinning = self.pinning(&target, self.reading(http));
        match step {
            Step::Pin => return pinning.pin(&posted(entry)?).await,
            Step::Unpin => return pinning.unpin(&posted(entry)?, announcement).await,
            Step::Delete(0) if entry.facts(&Step::Pin).is_some() => {
                pinning.withdraw(&posted(entry)?).await?;
            }
            _ => {}
        }
        let request = Announcing {
            matrix: self,
            target: &target,
            announcement,
            entry,
        }
        .asked(step)?;
        let response = http.answer(request).await?;
        Ok(match step {
            Step::Delete(_) => acted(target.read_act(Act::Delete, &response), self.waits),
            _ => landed(&target, &response, self.waits),
        })
    }

    /// The bot reading its room through `http`: as many events for each page
    /// of `read_back` as another chat sends messages in one.
    pub(crate) fn reading<'a, H: ?Sized>(&'a self, http: &'a H) -> Reading<'a, H> {
        Reading {
            http,
            waits: self.waits,
            pages: self.read_back.get() * SENT_PAGES,
            account: &self.account,
            unnamed: UNNAMED,
        }
    }

    /// The pins of the room `target`, read and written through `reading`.
    pub(crate) const fn pinning<'a, H: ?Sized>(
        &self,
        target: &'a Target,
        reading: Reading<'a, H>,
    ) -> Pinning<'a, H> {
        Pinning {
            target,
            reading,
            lookups: self.pin_lookups,
        }
    }
}

/// What a Matrix destination can do.
#[must_use]
pub fn profile() -> Profile {
    Profile {
        markup: MARKUP,
        measure: Measure::Bytes,
        limits: Limits {
            title: TITLE,
            text: TEXT,
            followup: TEXT,
            thread_name: TITLE,
        },
        features: Features {
            threads: Threads::Replies,
            crosspost: false,
            pins: Pins::Many,
            reads_back: true,
            edits: true,
            mentions: MentionStyle::Users(MENTION_ROOM),
            people: true,
            interactions: false,
        },
        symbols: Symbols::DEFAULT,
    }
}
