use herald_chat::{Cuts, Reading, Stopped, Untaken, settled};
use herald_core::{
    Announcement, Bullet, ChatProfile, Entry, Escape, Features, Fences, Heading, Limits, Links,
    Markup, Measure, MentionRoom, MentionStyle, PinLookups, Pins, Profile, ReadBack, Sent, Step,
    Symbols, Threads, Waits, Wording,
};
use herald_ports::{Answering as _, Credential, Learned, Unread};
use lunarlight_chat::{Account, Kind, Target};
use lunarlight_http::{Http, Request};

use crate::asked::Announcing;
use crate::domain::Domain;
use crate::interact::SECTION;
use crate::options::{OrgShared, RouteOptions};
use crate::pins::unpinned;
use crate::post::thread;

/// Slack's `mrkdwn`: entities escaped, links piped, headings starred.
pub const MARKUP: Markup = Markup {
    chat: ChatProfile::new(Escape::Entities, Links::Piped)
        .heading(Heading::Wrapped("*"))
        .emphasis("_")
        .strong("*")
        .strike("~")
        .fences(Fences::Bare),
    bullet: Bullet::Symbol('•'),
};

/// The longest title, in characters: a header block's text.
const TITLE: usize = 150;
/// The platform, as herald names it.
pub(crate) const SLACK: &str = "Slack";

/// What is said where Slack names no bot for the token.
const UNNAMED: &str = "Slack did not say which bot the token is; give a bot token (xoxb-…)";
/// What is said where Slack names no app for the bot.
const UNAPPED: &str = "Slack did not say which app the bot belongs to";

/// The base URL a destination reaches: `given`, or `domain`'s Web API for a
/// bot and its webhooks for a webhook.
fn base(given: Option<&str>, domain: Domain, credential: &Credential) -> String {
    given.map_or_else(
        || match credential {
            Credential::Bot(_) => domain.api(),
            Credential::Webhook(_) => domain.hooks(),
        },
        ToOwned::to_owned,
    )
}

/// One Slack destination, for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slack {
    pub(crate) api: String,
    given: Option<String>,
    pub(crate) credential: Credential,
    pub(crate) route: RouteOptions,
    pub(crate) read_back: ReadBack,
    pub(crate) pin_lookups: PinLookups,
    pub(crate) team: Option<String>,
    pub(crate) wording: Wording,
    pub(crate) waits: Waits,
    account: Learned<Account>,
    identity: Learned<Account>,
    pub(crate) org_shared: OrgShared,
    pub(crate) symbols: Symbols,
    pub(crate) cuts: Cuts,
}

impl Slack {
    /// The destination reached with `credential`, for a route whose Slack
    /// options are `route`, at `api` or Slack's own: its Web API for a bot,
    /// its webhooks for a webhook.
    #[must_use]
    pub fn new(credential: Credential, route: RouteOptions, api: Option<&str>) -> Self {
        let given = api.map(|api| api.trim_end_matches('/').to_owned());
        Self {
            api: base(given.as_deref(), Domain::default(), &credential),
            given,
            credential,
            route,
            read_back: ReadBack::DEFAULT,
            pin_lookups: PinLookups::DEFAULT,
            team: None,
            wording: Wording::default(),
            waits: Waits::DEFAULT,
            account: Learned::new(),
            identity: Learned::new(),
            org_shared: OrgShared::default(),
            symbols: Symbols::DEFAULT,
            cuts: Cuts::default(),
        }
    }

    /// The destination, counting a channel its Enterprise Grid organization
    /// shares as `org_shared` says.
    #[must_use]
    pub fn org_shared(self, org_shared: OrgShared) -> Self {
        Self { org_shared, ..self }
    }

    /// The destination, its posts writing `symbols` where its markup has
    /// none.
    #[must_use]
    pub fn spelling(self, symbols: Symbols) -> Self {
        Self { symbols, ..self }
    }

    /// The destination, waiting `waits` where Slack names no wait.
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

    /// The destination, its subscribe button labelled as `wording` words
    /// it.
    #[must_use]
    pub fn worded(self, wording: Wording) -> Self {
        Self { wording, ..self }
    }

    /// The destination, as an Enterprise Grid org-wide app installed in the
    /// workspace `team`, which each Web API call names.
    #[must_use]
    pub fn in_team(self, team: Option<&str>) -> Self {
        Self {
            team: team.map(ToOwned::to_owned),
            ..self
        }
    }

    /// The destination, on the Slack `domain` names, where no `api` was given.
    #[must_use]
    pub fn on(self, domain: Domain) -> Self {
        Self {
            api: base(self.given.as_deref(), domain, &self.credential),
            ..self
        }
    }

    /// The destination, reading back `read_back` pages of its own posts.
    #[must_use]
    pub fn reading_back(self, read_back: ReadBack) -> Self {
        Self { read_back, ..self }
    }

    /// The base URL it reaches, the only origin its `Http` may reach
    /// (ADR-0007).
    #[must_use]
    pub fn api(&self) -> &str {
        &self.api
    }

    /// What the destination can do, as the core plans with it.
    #[must_use]
    pub fn profile(&self) -> Profile {
        Profile {
            symbols: self.symbols,
            ..profile(self.credential.bot().is_some())
        }
    }

    /// How many messages it sends `announcement` in: those Lunarlight cuts
    /// its Markdown and its mentions into, or one where it cannot be cut,
    /// whose post then says why.
    pub(crate) fn parts(&self, announcement: &Announcement) -> u32 {
        thread(self, announcement)
            .map_or(1, |thread| u32::try_from(thread.len()).unwrap_or(u32::MAX))
    }

    /// The request for `step` of `announcement`, given what `entry` says
    /// already landed. An unpin's reads the channel's pins, each earlier one
    /// of which [`Slack::send`] then unpins.
    ///
    /// # Errors
    ///
    /// When Slack cannot take the step, or an earlier step it needs has not
    /// landed.
    pub fn request(
        &self,
        step_to_take: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Request, Untaken> {
        let announcing = Announcing {
            slack: self,
            announcement,
            entry,
        };
        Ok(announcing.asked(step_to_take)?.request)
    }

    /// Sends `step` of `announcement` and reads Slack's answer.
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
        let announcing = Announcing {
            slack: self,
            announcement,
            entry,
        };
        settled(self.taken(http, step_to_take, announcing).await)
    }

    async fn taken<H: Http + ?Sized>(
        &self,
        http: &H,
        step: &Step,
        announcing: Announcing<'_>,
    ) -> Result<Sent, Stopped> {
        let asked = announcing.asked(step)?;
        if *step == Step::Unpin {
            return unpinned(self, http, &asked.target, announcing).await;
        }
        let response = http.answer(asked.request.clone()).await?;
        match asked.read(&response, self.waits) {
            Sent::Landed(facts) if *step == Step::Post => {
                Ok(Sent::Landed(asked.linked(http, facts).await?))
            }
            sent => Ok(sent),
        }
    }

    /// The bot reading its channel through `http`.
    pub(crate) fn reading<'a, H: ?Sized>(&'a self, http: &'a H) -> Reading<'a, H> {
        Reading {
            http,
            waits: self.waits,
            pages: self.read_back.get(),
            account: &self.account,
            unnamed: UNNAMED,
        }
    }

    /// Whom herald posts as (ADR-0011), asked through `reading` of `target`
    /// once and kept: its bot, and the app the bot belongs to, which each
    /// message read back as its own names.
    pub(crate) async fn identity<H: Http + ?Sized>(
        &self,
        reading: &Reading<'_, H>,
        target: &Target,
    ) -> Result<Account, Stopped> {
        if let Some(known) = self.identity.get() {
            return Ok(known.clone());
        }
        let bot = reading.account(target).await?;
        let named = reading
            .asked(target.app(&bot)?, |response| {
                match target.read_app(&bot, response) {
                    Err(error) if error.reason() == Kind::BadId => Ok(None),
                    read => read.map(Some),
                }
            })
            .await?
            .ok_or_else(|| Stopped::Told(Sent::Refused(UNAPPED.to_owned())))?;
        Ok(self.identity.learn(named).clone())
    }
}

/// The mentions a message holds: one section of them, each `<@USER> `.
const MENTION_ROOM: MentionRoom = MentionRoom {
    first: SECTION,
    rest: SECTION,
    copies: 1,
    overhead: 4,
};

/// What a Slack destination can do: as a bot, or through a webhook.
#[must_use]
pub fn profile(bot: bool) -> Profile {
    Profile {
        markup: MARKUP,
        measure: Measure::Chars,
        limits: Limits {
            title: TITLE,
            text: SECTION,
            followup: SECTION,
            thread_name: TITLE,
        },
        features: Features {
            threads: if bot { Threads::Replies } else { Threads::None },
            crosspost: false,
            pins: if bot { Pins::Many } else { Pins::None },
            reads_back: bot,
            edits: bot,
            mentions: MentionStyle::Users(MENTION_ROOM),
            people: true,
            interactions: bot,
        },
        symbols: Symbols::DEFAULT,
    }
}
