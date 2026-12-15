use herald_core::{
    Announcement, Bullet, Declined, Emphases, Entry, Escape, Features, Fences, Heading, Limits,
    Links, Markup, Measure, MentionStyle, Pins, Profile, ReadBack, Sent, Step, Threads, Waits,
};
use herald_ports::{Answering as _, Learned, Unread};
use jiff::SignedDuration;
use lunarlight_http::{Http, Request};
use lunarlight_secret::Secret;

use crate::options::RouteOptions;
use crate::read::read;
use crate::request::step;

/// Plain text, as Mastodon shows it.
pub const MASTODON_MARKUP: Markup = Markup {
    escape: Escape::Neutral,
    links: Links::Spelled,
    heading: Heading::Bare,
    marks: Emphases {
        emphasis: "",
        strong: "",
        strike: "",
    },
    fences: Fences::None,
    bullet: Bullet::Symbol('-'),
    html: false,
    pills: None,
};

/// The most characters Mastodon takes in a status, where a route gives no
/// limit of its server's own.
pub const LIMIT: usize = 500;
/// The two blank lines between the title, the text and the link.
const BREAKS: usize = 4;
/// The platform, as herald names it.
pub(crate) const PLATFORM: &str = "Mastodon";

/// One Mastodon destination, for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mastodon {
    pub(crate) server: String,
    pub(crate) token: Secret<String>,
    pub(crate) route: RouteOptions,
    pub(crate) read_back: ReadBack,
    pub(crate) waits: Waits,
    pub(crate) account: Learned<String>,
}

impl Mastodon {
    /// The waits where the config sets none: a limit lasts as long as
    /// Mastodon's own windows, five minutes.
    pub const WAITS: Waits = Waits {
        limited: SignedDuration::from_mins(5),
        ..Waits::DEFAULT
    };

    /// The account whose access token is `token`, on the server at `server`,
    /// for a route whose Mastodon options are `route`.
    #[must_use]
    pub fn new(server: &str, token: Secret<String>, route: RouteOptions) -> Self {
        Self {
            server: server.trim_end_matches('/').to_owned(),
            token,
            route,
            read_back: ReadBack::DEFAULT,
            waits: Self::WAITS,
            account: Learned::new(),
        }
    }

    /// The destination, waiting `waits` where the server names no wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// The destination, reading back `read_back` pages of its own posts.
    #[must_use]
    pub fn reading_back(self, read_back: ReadBack) -> Self {
        Self { read_back, ..self }
    }

    /// The base URL of the server it reaches, the only origin its `Http` may
    /// reach (ADR-0007).
    #[must_use]
    pub fn api(&self) -> &str {
        &self.server
    }

    /// What the destination can do, as the core plans with it.
    #[must_use]
    pub fn profile(&self) -> Profile {
        profile(&self.route)
    }

    /// The request for `step` of `announcement`, given what `entry` says
    /// already landed.
    ///
    /// # Errors
    ///
    /// When Mastodon cannot take the step, or an earlier step it needs has
    /// not landed.
    pub fn request(
        &self,
        step_to_take: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Request, Declined> {
        step(self, step_to_take, announcement, entry)
    }

    /// Sends `step` of `announcement` and reads Mastodon's answer.
    ///
    /// # Errors
    ///
    /// When the request got no response at all.
    pub async fn send<H: Http + ?Sized>(
        &self,
        http: &H,
        step_to_take: &Step,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        let request = match self.request(step_to_take, announcement, entry) {
            Ok(request) => request,
            Err(refusal) => return Ok(Sent::Refused(refusal.to_string())),
        };
        let response = http.answer(request).await?;
        if herald_core::already_deleted(step_to_take, response.status) {
            return Ok(Sent::Landed(herald_core::Facts::default()));
        }
        Ok(read(&response, self.waits))
    }
}

/// The fewest characters a status of `route` must be allowed: its title,
/// its link, the breaks between them, one character of text, and its
/// content warning, which the server counts with the status.
#[must_use]
pub fn shortest(route: &RouteOptions) -> usize {
    route.title() + BREAKS + route.link_length() + 1 + warning(route)
}

fn warning(route: &RouteOptions) -> usize {
    route
        .content_warning
        .as_deref()
        .map_or(0, |warning| warning.chars().count())
}

/// What a Mastodon destination can do, for a route with `route`'s options.
#[must_use]
pub fn profile(route: &RouteOptions) -> Profile {
    let limit = route.limit.unwrap_or(LIMIT);
    let each = limit.saturating_sub(warning(route));
    Profile {
        markup: MASTODON_MARKUP,
        measure: Measure::Chars,
        limits: Limits {
            title: route.title(),
            text: each
                .saturating_sub(route.title() + BREAKS + route.link_length())
                .max(1),
            followup: each.max(1),
            thread_name: route.title(),
        },
        features: Features {
            threads: Threads::Replies,
            crosspost: false,
            pins: Pins::None,
            reads_back: true,
            edits: true,
            mentions: MentionStyle::None,
            people: false,
            interactions: false,
        },
        symbols: herald_core::Symbols::DEFAULT,
    }
}
