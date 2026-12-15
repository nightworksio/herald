use std::collections::BTreeMap;

use herald_core::itself::USER_AGENT;
use herald_core::status;
use herald_core::{Address, Cursor, Draft, ENTRY_LINK, Event, Identity, Kind, Polled, digest};
use herald_ports::Answered as _;
use herald_wire::{SourceError, answered};
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use lunarlight_feed::{Entry, Limits, Markup, Options, Text};
use lunarlight_http::{Method, Request, Response, percent};
use lunarlight_redact::Gate;
use lunarlight_secret::{Secret, SecretText};

use crate::html::{plain, within};
use crate::options::{FeedOptions, FeedUrl};

/// What a feed is called in an error.
const WHAT: &str = "the feed";
/// What herald asks a feed's server for.
const ACCEPT: &str = "application/atom+xml, application/rss+xml, application/feed+json, application/xml;q=0.9, text/xml;q=0.9, application/json;q=0.9, */*;q=0.1";

/// One RSS 2.0, Atom 1.0 or JSON Feed 1.1 feed, whose entries are asked
/// for. Its `Debug` shows a URL read from a secret by the secret's name
/// alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    located: Located,
    reading: herald_wire::Reading,
    guard_path: Option<bool>,
}

/// Where a feed is read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Located {
    /// At the URL the config writes.
    Plain(String),
    /// At the URL a secret holds.
    Secret(Secret<String>),
    /// At the URL the secret of this name holds, which was not read.
    Unread(String),
}

/// The fewest bytes a part of a secret feed's URL may be told from a text
/// holding it by chance: a feed whose URL holds a shorter part shows each
/// link as its origin alone, and no feed or entry title and no body.
const SHORTEST: usize = 8;

/// The fewest bytes a part of a secret feed's URL's path holding no digit
/// is taken as a token by.
const WORDY: usize = 20;

/// What a poll of a feed asks at, and names its entries by.
struct Reached<'a> {
    url: &'a str,
    address: Address,
    secret: Option<&'a Secret<String>>,
    guard: Option<Guard>,
}

/// What keeps the parts of a secret feed's URL out of everything its
/// entries show: the URL as written and as WHATWG writes it; each value of
/// its query, each name it gives no value, its user, its password and its
/// fragment, whatever their length; each other name of its query of at
/// least [`SHORTEST`] bytes; and of its path, each segment and each part
/// of a segment up to one of its dots that looks like a token, or where
/// the path is guarded whole, the path and each segment and such part of
/// at least [`SHORTEST`] bytes; each as written and decoded, in any case.
struct Guard {
    /// What finds each part, in lowercase, anywhere in a text in
    /// lowercase, raw or decoded.
    gate: Gate,
    /// Whether the URL holds a value, a name with no value, a user, a
    /// password or a fragment shorter than [`SHORTEST`].
    short: bool,
}

impl Guard {
    /// The guard of the feed at `url`, as `address` reads it; nothing
    /// where its parts cannot be looked for, so nothing it links is shown.
    fn of(url: &str, address: &Address, whole_path: bool) -> Option<Self> {
        let decoded = |part: &str| String::from_utf8_lossy(&percent::decode(part)).into_owned();
        let mut named: Vec<String> = Vec::new();
        let mut valued: Vec<String> = Vec::new();
        for (name, value) in address.query_parts() {
            match value {
                Some(value) => {
                    named.extend([name.to_owned(), decoded(name)]);
                    valued.extend([value.to_owned(), decoded(value)]);
                }
                None => valued.extend([name.to_owned(), decoded(name)]),
            }
        }
        for (name, value) in address.query_pairs() {
            named.push(name);
            valued.push(value);
        }
        for part in [
            Some(address.username()),
            address.password(),
            address.fragment(),
        ]
        .into_iter()
        .flatten()
        {
            valued.extend([part.to_owned(), decoded(part)]);
        }
        valued.retain(|part| !part.trim().is_empty());
        let path = address.path();
        let mut pathed: Vec<String> = Vec::new();
        if whole_path {
            pathed.extend([path.to_owned(), decoded(path)]);
        }
        for segment in path.split('/') {
            let prefixes = segment
                .match_indices('.')
                .map(|(at, _)| &segment[..at])
                .chain([segment]);
            for part in prefixes.filter(|part| whole_path || tokenish(part)) {
                pathed.extend([part.to_owned(), decoded(part)]);
            }
        }
        let short = valued.iter().any(|part| part.len() < SHORTEST);
        let parts = [url.to_owned(), address.written().to_owned()]
            .into_iter()
            .chain(valued)
            .chain(
                named
                    .into_iter()
                    .chain(pathed)
                    .filter(|part| part.len() >= SHORTEST),
            );
        let looked: Vec<Secret<String>> =
            parts.map(|part| Secret::new(part.to_lowercase())).collect();
        Gate::new(&looked).ok().map(|gate| Self { gate, short })
    }

    /// Whether `text` holds a part it looks for, in any case.
    fn finds(&self, text: &str) -> bool {
        self.gate.finds(text.to_lowercase().as_bytes())
    }
}

/// Whether `part`, of a path, looks like a token: at least [`SHORTEST`]
/// bytes holding a letter and a digit, or at least [`WORDY`] bytes.
fn tokenish(part: &str) -> bool {
    let holds = |test: fn(&u8) -> bool| part.bytes().any(|byte| test(&byte));
    (part.len() >= SHORTEST && holds(u8::is_ascii_alphabetic) && holds(u8::is_ascii_digit))
        || part.len() >= WORDY
}

impl Reached<'_> {
    /// What the identity of each entry opens with: the feed's host, and a
    /// digest of its URL, which no identity holds.
    fn base(&self) -> String {
        format!("{}/feed/{}", self.address.host(), digest(self.url))
    }

    /// What of `link`, an entry's, is shown: the whole of a link of a feed
    /// the config writes; and of a feed read from a secret, the whole of
    /// one that holds no part of its URL, where the URL holds no part too
    /// short to look for, or else its origin where that holds none, and
    /// nothing where its parts cannot be looked for.
    fn shown(&self, link: &str) -> Option<String> {
        if self.secret.is_none() {
            return Some(link.to_owned());
        }
        let guard = self.guard.as_ref()?;
        if !guard.short && !guard.finds(link) {
            return Some(link.to_owned());
        }
        Address::parse(link)
            .map(|linked| linked.origin())
            .filter(|origin| !guard.finds(origin))
    }

    /// Whether `text`, a feed's or an entry's title or an entry's body, may
    /// be shown: any of a feed the config writes, and of a feed read from
    /// a secret, one that holds no part of its URL, where the URL holds no
    /// part too short to look for.
    fn shows(&self, text: &str) -> bool {
        self.secret.is_none()
            || self
                .guard
                .as_ref()
                .is_some_and(|guard| !guard.short && !guard.finds(text))
    }
}

/// The time a server's `Date` header names: RFC 3339, RFC 2822, or a
/// date or a time with no offset, which is read as UTC.
fn when(text: &str) -> Option<Timestamp> {
    let text = text.trim();
    let civil = || {
        text.parse::<DateTime>()
            .ok()
            .and_then(|civil| civil.to_zoned_datetime(TimeZone::UTC).ok())
            .map(|zoned| zoned.timestamp())
    };
    text.parse::<Timestamp>()
        .ok()
        .or_else(|| {
            jiff::fmt::rfc2822::parse(text)
                .ok()
                .map(|zoned| zoned.timestamp())
        })
        .or_else(civil)
}

fn unreadable(reason: impl std::fmt::Display) -> SourceError {
    SourceError::Unreadable {
        what: WHAT,
        reason: reason.to_string(),
    }
}

/// The feed's title and its entries, as `bytes` write them in RSS, Atom
/// or JSON Feed, read within `parse` bytes.
fn read(bytes: &[u8], parse: usize) -> Result<(String, Vec<Entry>), SourceError> {
    let options = Options::new()
        .limits(Limits::default().bytes(parse))
        .entries(usize::MAX);
    let feed = lunarlight_feed::read(bytes, &options).map_err(|error| match error.reason() {
        lunarlight_feed::Kind::NotAFeed => unreadable("it is neither RSS, Atom nor JSON Feed"),
        lunarlight_feed::Kind::TooLarge { .. } => SourceError::TooLarge {
            what: WHAT,
            limit: parse,
        },
        lunarlight_feed::Kind::Encoding => unreadable("it is not written in UTF-8"),
        lunarlight_feed::Kind::TooDeep { limit } => {
            unreadable(format!("it nests more than {limit} deep"))
        }
        lunarlight_feed::Kind::Json(_) => {
            unreadable(format!("its JSON cannot be read at line {}", error.line()))
        }
        _ => unreadable(format!("its XML cannot be read at line {}", error.line())),
    })?;
    let title = feed.title().map(titled).unwrap_or_default();
    Ok((title, feed.into_entries()))
}

/// The HTML `text` is written in: itself where it is markup, and escaped
/// where it is plain text.
fn html(text: &Text) -> String {
    match text.markup() {
        Markup::Plain => escaped_text(text.as_str()),
        _ => text.as_str().to_owned(),
    }
}

/// The title `text` names: plain text on one line.
fn titled(text: &Text) -> String {
    match text.markup() {
        Markup::Plain => text
            .as_str()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        _ => plain(text.as_str()),
    }
}

/// Plain text as HTML that shows it as it is.
fn escaped_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

impl Feed {
    /// The feed `options` name, at the URL the config writes, or with no
    /// URL where a secret holds it.
    #[must_use]
    pub fn new(options: &FeedOptions) -> Self {
        Self::of(options, None)
    }

    /// The feed `options` name, its URL read from `secret` where a secret
    /// holds it.
    #[must_use]
    pub fn of(options: &FeedOptions, secret: Option<Secret<String>>) -> Self {
        let located = match (&options.url, secret) {
            (FeedUrl::Plain(url), _) => Located::Plain(url.trim().to_owned()),
            (FeedUrl::Secret(_), Some(secret)) => {
                let url = secret.expose().trim().to_owned();
                Located::Secret(Secret::named_if(secret.name(), url))
            }
            (FeedUrl::Secret(named), None) => Located::Unread(named.secret.clone()),
        };
        Self {
            located,
            reading: options.reading(),
            guard_path: options.guard_path,
        }
    }

    /// How a poll of it reads.
    #[must_use]
    pub const fn reading(&self) -> herald_wire::Reading {
        self.reading
    }

    /// Why its entries show only their origins, where the URL a secret
    /// holds carries a query value of at least [`SHORTEST`] bytes, a
    /// credential beside which its path may be only its address, and
    /// `guard_path` is left to guard that path whole (ADR-0003).
    #[must_use]
    pub fn path_note(&self) -> Option<String> {
        let Located::Secret(secret) = &self.located else {
            return None;
        };
        let address = Address::parse(secret.expose())?;
        let credentialed = address
            .query_parts()
            .into_iter()
            .filter_map(|(_, value)| value)
            .any(|value| value.len() >= SHORTEST);
        (credentialed && self.guard_path.is_none()).then(|| {
            format!(
                "the URL the secret {} holds carries a credential in its query, and guard_path is not set, so its whole path is kept out of what its entries show and an entry linking under it shows its origin alone; set guard_path = false where the path is only the feed's address, as a repository's feed authenticated by ?token= or ?feed_token= is",
                secret.name().unwrap_or_default()
            )
        })
    }

    /// The base URL of everything it asks: the feed's own; the origin
    /// alone of one a secret holds; none where that secret was not read.
    #[must_use]
    pub fn api(&self) -> String {
        match &self.located {
            Located::Plain(url) => url.clone(),
            Located::Secret(secret) => Address::parse(secret.expose())
                .map(|address| address.origin())
                .unwrap_or_default(),
            Located::Unread(_) => String::new(),
        }
    }

    /// Where a poll asks and how it names the entries: the feed's URL,
    /// read as a web address.
    ///
    /// # Errors
    ///
    /// Where the secret holding the URL was not read, or holds no web
    /// address; the error names the secret, never what it holds.
    fn reached(&self) -> Result<Reached<'_>, SourceError> {
        let (url, secret) = match &self.located {
            Located::Plain(url) => (url.as_str(), None),
            Located::Secret(secret) => (secret.expose().as_str(), Some(secret)),
            Located::Unread(name) => {
                return Err(unreadable(format!(
                    "its URL is held in the secret {name}, which was not read"
                )));
            }
        };
        let address = Address::parse(url)
            .filter(|_| herald_core::web_url(url))
            .ok_or_else(|| match secret {
                Some(held) => unreadable(format!(
                    "the secret {} holds no web address",
                    held.name().unwrap_or_default()
                )),
                None => unreadable(format!("\"{url}\" is not a web address")),
            })?;
        let guard = secret.and_then(|_| Guard::of(url, &address, self.guard_path.unwrap_or(true)));
        Ok(Reached {
            url,
            address,
            secret,
            guard,
        })
    }

    /// The request for the feed, conditional on the validators `cursor`
    /// holds: its URL sent as a secret where a secret holds it.
    ///
    /// # Errors
    ///
    /// Where the secret holding the URL was not read, or holds no web
    /// address.
    pub fn request(&self, cursor: Option<&Cursor>) -> Result<Request, SourceError> {
        let reached = self.reached()?;
        let url = match reached.secret {
            Some(secret) => SecretText::secret(secret.clone()),
            None => SecretText::plain(reached.url.to_owned()),
        };
        let request = herald_ports::request(Method::Get, url)
            .at_most(self.reading.parse)
            .accepting(ACCEPT)
            .identified(USER_AGENT);
        Ok(request.conditional(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        ))
    }

    /// Whether the server's answer to [`Feed::request`] says nothing changed
    /// since the cursor's validators.
    #[must_use]
    pub fn unchanged(response: &Response) -> bool {
        response.status == status::NOT_MODIFIED
    }

    /// The newest entries in the server's answer to [`Feed::request`], the
    /// newest first. An entry that gives no time of its own takes the time
    /// of the answer.
    ///
    /// # Errors
    ///
    /// When the server did not answer with RSS, Atom or JSON Feed.
    pub fn entries(&self, response: &Response) -> Result<Polled, SourceError> {
        self.entries_since(response, None)
    }

    /// [`Feed::entries`], each entry `cursor` has seen under the identity
    /// a feed's entry took before it was named by a digest of the feed's
    /// URL, its URL and its id, renamed.
    ///
    /// # Errors
    ///
    /// As [`Feed::entries`].
    pub fn entries_since(
        &self,
        response: &Response,
        cursor: Option<&Cursor>,
    ) -> Result<Polled, SourceError> {
        let reached = self.reached()?;
        answered(WHAT, response)?;
        let (feed_title, entries) = read(response.whole(), self.reading.parse)?;
        let answered_at = response
            .headers
            .get("date")
            .and_then(|date| when(&date.expose()));
        let project = if feed_title.is_empty() || !reached.shows(&feed_title) {
            reached.address.host().to_owned()
        } else {
            feed_title
        };
        let mut renamed = BTreeMap::new();
        let mut events = Vec::new();
        for entry in &entries {
            let Some((event, before)) = self.event(&reached, &project, entry, answered_at) else {
                continue;
            };
            if cursor.is_some_and(|cursor| cursor.seen.contains(&before)) {
                renamed.insert(before, event.identity().clone());
            }
            events.push(event);
        }
        events.sort_by_key(|event| std::cmp::Reverse(event.occurred()));
        events.truncate(self.reading.page);
        let kept = herald_wire::validators(response);
        Ok(Polled {
            events,
            etag: kept.etag,
            last_modified: kept.last_modified,
            renamed,
            ..Polled::default()
        })
    }

    /// The event `entry` makes, of the feed `reached` as `project`, and the
    /// identity it took before entries were named by a digest of the
    /// feed's URL, or none where neither the entry nor the answer gives a
    /// time.
    fn event(
        &self,
        reached: &Reached<'_>,
        project: &str,
        entry: &Entry,
        answered_at: Option<Timestamp>,
    ) -> Option<(Event, Identity)> {
        let own = entry.time();
        let occurred = own.or(answered_at)?;
        let written = entry
            .written_link()
            .filter(|link| herald_core::web_url(link))
            .map(ToOwned::to_owned);
        let title = entry.title().map(titled).unwrap_or_default();
        let named = entry
            .id()
            .filter(|id| !id.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| written.clone())
            .unwrap_or_else(|| {
                let date = own.map(|own| own.to_string()).unwrap_or_default();
                digest(&format!("{title}\n{date}"))
            });
        let link = written.and_then(|link| reached.shown(&link));
        let body = entry
            .body()
            .map(|text| within(&html(text), self.reading.parse))
            .filter(|body| reached.shows(body));
        let title = Some(title)
            .filter(|title| reached.shows(title))
            .unwrap_or_default();
        let title = if title.is_empty() {
            link.clone().unwrap_or_else(|| project.to_owned())
        } else {
            title
        };
        let entry_named = match reached.secret {
            Some(_) => digest(&named),
            None => named.clone(),
        };
        let draft = Draft {
            identity: format!("{}#{entry_named}", reached.base()),
            kind: Kind::FEED_ENTRY,
            project: project.to_owned(),
            title,
            body: body.unwrap_or_default(),
            links: link
                .map(|link| BTreeMap::from([(ENTRY_LINK.to_owned(), link)]))
                .unwrap_or_default(),
            attributes: BTreeMap::new(),
            occurred,
        };
        let before = Identity::new(format!("{}#{named}", reached.url).trim());
        let fixed = entry.published().is_some();
        Event::normalise(draft)
            .ok()
            .map(|event| if fixed { event.at_fixed_time() } else { event })
            .map(|event| (event, before))
    }
}

/// The project a feed at `url` that names no title announces as: its
/// host, or the URL itself where it names none.
pub(crate) fn untitled(url: &str) -> String {
    Address::parse(url).map_or_else(|| url.to_owned(), |url| url.host().to_owned())
}
