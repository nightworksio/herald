use herald_core::{
    Announcement, Bullet, Declined, Emphases, Entry, Escape, Facts, Features, Fences, Heading,
    Limits, Links, Marker, Markup, Measure, MentionRoom, MentionStyle, PinLookups, Pins, Profile,
    ReadBack, Sent, Step, Threads, Waits, Wording, unreserved,
};
use herald_ports::{Answering as _, Credential, Learned, Unread};
use lunarlight_http::{Http, Request};
use serde_json::Value;

use crate::domain::Domain;
use crate::interact::SECTION;
use crate::options::{OrgShared, RouteOptions};
use crate::read::{failure, json, read, text};
use crate::request::{EVENT, ROUTE, channel, get, pin, posted, step};
use crate::web_api::{
    AUTH_TEST, BOTS_INFO, CHAT_GET_PERMALINK, CONVERSATIONS_HISTORY, PINS_REMOVE,
};

/// Slack's `mrkdwn`: entities escaped, links piped, headings starred.
pub const MARKUP: Markup = Markup {
    escape: Escape::Entities,
    links: Links::Piped,
    heading: Heading::Wrapped("*"),
    marks: Emphases {
        emphasis: "_",
        strong: "*",
        strike: "~",
    },
    fences: Fences::Bare,
    bullet: Bullet::Symbol('•'),
    html: false,
    pills: None,
};

/// The longest title, in characters: a header block's text.
const TITLE: usize = 150;
/// What Slack answers for a pin already in place.
const ALREADY_PINNED: &str = "already_pinned";
/// What Slack answers a deletion of a message already gone.
const MESSAGE_GONE: &str = "message_not_found";
/// What Slack answers for an unpin of a message no longer pinned, or gone.
const UNPINNED: [&str; 2] = ["no_pin", "message_not_found"];
/// What Slack answers when part of a request may have taken effect, or
/// when the answer says nothing about the request itself.
pub(crate) const UNSETTLED: [&str; 5] = [
    "fatal_error",
    "internal_error",
    "service_unavailable",
    "request_timeout",
    "ratelimited",
];
/// The platform, as herald names it.
pub(crate) const SLACK: &str = "Slack";

/// An answer read, a reason to stop with, or no answer at all.
pub(crate) type ApiAnswer<T> = Result<Result<T, Sent>, Unread>;

/// The identity herald posts as (ADR-0011): its bot, and the app it
/// belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) bot: String,
    pub(crate) app: String,
}

impl Identity {
    /// Whether `message` was posted by this identity.
    pub(crate) fn posted(&self, message: &Value) -> bool {
        text(message, "bot_id") == Some(self.bot.as_str())
            && text(message, "app_id") == Some(self.app.as_str())
    }
}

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
    pub(crate) identity: Learned<Identity>,
    pub(crate) org_shared: OrgShared,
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
            identity: Learned::new(),
            org_shared: OrgShared::default(),
        }
    }

    /// The destination, counting a channel its Enterprise Grid organization
    /// shares as `org_shared` says.
    #[must_use]
    pub fn org_shared(self, org_shared: OrgShared) -> Self {
        Self { org_shared, ..self }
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
        profile(matches!(self.credential, Credential::Bot(_)))
    }

    /// The request for `step` of `announcement`, given what `entry` says
    /// already landed. An unpin is read, then written, by [`Slack::send`].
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
    ) -> Result<Request, Declined> {
        step(self, step_to_take, announcement, entry)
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
        let request = match self.request(step_to_take, announcement, entry) {
            Ok(request) => request,
            Err(refusal) => return Ok(Sent::Refused(refusal.to_string())),
        };
        match step_to_take {
            Step::Unpin => self.unpin(http, request, announcement, entry).await,
            Step::Pin => {
                let answer = http.answer(request).await?;
                let body = json(&answer);
                if text(&body, "error") == Some(ALREADY_PINNED) {
                    return Ok(Sent::Landed(Facts::default()));
                }
                Ok(failure(&answer, &body, self.waits).unwrap_or(Sent::Landed(Facts::default())))
            }
            Step::Post => match read(&http.answer(request).await?, self.waits) {
                Sent::Landed(facts) => Ok(Sent::Landed(self.linked(http, facts).await?)),
                sent => Ok(sent),
            },
            Step::Delete(_) => {
                let answer = http.answer(request).await?;
                let body = json(&answer);
                if text(&body, "error") == Some(MESSAGE_GONE) {
                    return Ok(Sent::Landed(Facts::default()));
                }
                Ok(failure(&answer, &body, self.waits).unwrap_or(Sent::Landed(Facts::default())))
            }
            _ => Ok(read(&http.answer(request).await?, self.waits)),
        }
    }

    /// `facts` with the message's permalink, where Slack gives one. A post
    /// whose permalink cannot be read has still landed.
    async fn linked<H: Http + ?Sized>(&self, http: &H, facts: Facts) -> Result<Facts, Unread> {
        let (Some(ts), Ok(channel)) = (facts.message.as_deref(), channel(self)) else {
            return Ok(facts);
        };
        let asked = format!(
            "channel={}&message_ts={}",
            unreserved(channel),
            unreserved(ts)
        );
        let answer = http.answer(get(self, CHAT_GET_PERMALINK, &asked)).await?;
        let body = json(&answer);
        let permalink = failure(&answer, &body, self.waits)
            .is_none()
            .then(|| text(&body, "permalink").map(ToOwned::to_owned))
            .flatten();
        Ok(Facts { permalink, ..facts })
    }

    /// Unpins the route's earlier pins: the one the store remembers, or else
    /// each of herald's own pins that carries the route's marker. The
    /// announcement's own pin stays (ADR-0011).
    async fn unpin<H: Http + ?Sized>(
        &self,
        http: &H,
        listing: Request,
        announcement: &Announcement,
        entry: &Entry,
    ) -> Result<Sent, Unread> {
        let (channel, post) = match (
            channel(self),
            posted(entry, &Step::Post, "the announcement's message"),
        ) {
            (Ok(channel), Ok(post)) => (channel, post),
            (Err(refusal), _) | (_, Err(refusal)) => return Ok(Sent::Refused(refusal.to_string())),
        };
        let stale = match &announcement.replaces {
            Some(remembered) => vec![remembered.clone()],
            None => match self
                .routed(http, listing, channel, post, &announcement.marks.route)
                .await?
            {
                Ok(stale) => stale,
                Err(sent) => return Ok(sent),
            },
        };
        for ts in stale.iter().filter(|ts| *ts != post) {
            let answer = http.answer(pin(self, PINS_REMOVE, channel, ts)).await?;
            let body = json(&answer);
            if text(&body, "error").is_some_and(|error| UNPINNED.contains(&error)) {
                continue;
            }
            if let Some(sent) = failure(&answer, &body, self.waits) {
                return Ok(sent);
            }
        }
        Ok(Sent::Landed(Facts::default()))
    }

    /// The pinned messages of `channel` other than `post`, listed by
    /// `listing`, that herald's own identity posted and whose metadata
    /// carries the route's marker `route`.
    async fn routed<H: Http + ?Sized>(
        &self,
        http: &H,
        listing: Request,
        channel: &str,
        post: &str,
        route: &Marker,
    ) -> ApiAnswer<Vec<String>> {
        let answer = http.answer(listing).await?;
        let listed = json(&answer);
        if let Some(sent) = failure(&answer, &listed, self.waits) {
            return Ok(Err(sent));
        }
        let identity = match identity(self, http).await? {
            Ok(identity) => identity,
            Err(sent) => return Ok(Err(sent)),
        };
        let own: Vec<&str> = listed
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.get("message"))
            .filter(|message| identity.posted(message))
            .filter_map(|message| text(message, "ts"))
            .filter(|ts| *ts != post)
            .collect();
        if let Some(over) = self.pin_lookups.over(own.len()) {
            return Ok(Err(Sent::Refused(over)));
        }
        let mut stale = Vec::new();
        for ts in own {
            let asked = format!(
                "channel={}&latest={ts}&oldest={ts}&inclusive=true&limit=1&include_all_metadata=true",
                unreserved(channel),
                ts = unreserved(ts)
            );
            let answer = http
                .answer(get(self, CONVERSATIONS_HISTORY, &asked))
                .await?;
            let found = json(&answer);
            if let Some(sent) = failure(&answer, &found, self.waits) {
                return Ok(Err(sent));
            }
            let routed = found
                .get("messages")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .any(|message| {
                    identity.posted(message) && carried(message, ROUTE) == Some(route.as_str())
                });
            if routed {
                stale.push(ts.to_owned());
            }
        }
        Ok(Ok(stale))
    }
}

/// The marker `field` of a message's herald metadata.
pub(crate) fn carried<'a>(message: &'a Value, field: &str) -> Option<&'a str> {
    let metadata = message.get("metadata")?;
    (text(metadata, "event_type") == Some(EVENT))
        .then(|| {
            metadata
                .get("event_payload")
                .and_then(|payload| text(payload, field))
        })
        .flatten()
}

/// Who the bot token is: its bot, from `auth.test`, and that bot's app,
/// from `bots.info`.
pub(crate) async fn identity<H: Http + ?Sized>(slack: &Slack, http: &H) -> ApiAnswer<Identity> {
    if let Some(identity) = slack.identity.get() {
        return Ok(Ok(identity.clone()));
    }
    let answer = http.answer(get(slack, AUTH_TEST, "")).await?;
    let tested = json(&answer);
    if let Some(sent) = failure(&answer, &tested, slack.waits) {
        return Ok(Err(sent));
    }
    let Some(bot) = text(&tested, "bot_id") else {
        return Ok(Err(Sent::Refused(
            "Slack did not say which bot the token is; give a bot token (xoxb-…)".to_owned(),
        )));
    };
    let answer = http
        .answer(get(slack, BOTS_INFO, &format!("bot={}", unreserved(bot))))
        .await?;
    let info = json(&answer);
    if let Some(sent) = failure(&answer, &info, slack.waits) {
        return Ok(Err(sent));
    }
    let Some(app) = info.get("bot").and_then(|bot| text(bot, "app_id")) else {
        return Ok(Err(Sent::Refused(
            "Slack did not say which app the bot belongs to".to_owned(),
        )));
    };
    Ok(Ok(slack
        .identity
        .learn(Identity {
            bot: bot.to_owned(),
            app: app.to_owned(),
        })
        .clone()))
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
        symbols: herald_core::Symbols::DEFAULT,
    }
}
