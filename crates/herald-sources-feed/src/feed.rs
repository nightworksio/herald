use std::collections::BTreeMap;

use herald_core::itself::USER_AGENT;
use herald_core::status;
use herald_core::{Address, Cursor, Draft, ENTRY_LINK, Event, Kind, Polled, digest};
use herald_ports::Answered as _;
use herald_wire::{SourceError, answered};
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use lunarlight_feed::{Entry, Limits, Markup, Options, Text};
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::SecretText;

use crate::html::{plain, within};
use crate::options::FeedOptions;

/// What a feed is called in an error.
const WHAT: &str = "the feed";
/// What herald asks a feed's server for.
const ACCEPT: &str = "application/atom+xml, application/rss+xml, application/feed+json, application/xml;q=0.9, text/xml;q=0.9, application/json;q=0.9, */*;q=0.1";

/// One RSS 2.0, Atom 1.0 or JSON Feed 1.1 feed, whose entries are asked
/// for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    url: String,
    reading: herald_wire::Reading,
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
    /// The feed `options` name.
    #[must_use]
    pub fn new(options: &FeedOptions) -> Self {
        Self {
            url: options.url.trim().to_owned(),
            reading: options.reading(),
        }
    }

    /// How a poll of it reads.
    #[must_use]
    pub const fn reading(&self) -> herald_wire::Reading {
        self.reading
    }

    /// The base URL of everything it asks: the feed's own.
    #[must_use]
    pub fn api(&self) -> &str {
        &self.url
    }

    /// The request for the feed, conditional on the validators `cursor`
    /// holds.
    #[must_use]
    pub fn request(&self, cursor: Option<&Cursor>) -> Request {
        let request = herald_ports::request(Method::Get, SecretText::plain(self.url.clone()))
            .at_most(self.reading.parse)
            .accepting(ACCEPT)
            .identified(USER_AGENT);
        request.conditional(
            cursor.and_then(|cursor| cursor.etag.as_deref()),
            cursor.and_then(|cursor| cursor.last_modified.as_deref()),
        )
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
    /// When the server did not answer with RSS, Atom or JSON Feed, or an
    /// entry makes no event.
    pub fn entries(&self, response: &Response) -> Result<Polled, SourceError> {
        answered(WHAT, response)?;
        let (feed_title, entries) = read(response.whole(), self.reading.parse)?;
        let answered_at = response
            .headers
            .get("date")
            .and_then(|date| when(&date.expose()));
        let project = if feed_title.is_empty() {
            untitled(&self.url)
        } else {
            feed_title
        };
        let mut events = entries
            .iter()
            .filter_map(|entry| self.event(&project, entry, answered_at).transpose())
            .collect::<Result<Vec<Event>, SourceError>>()?;
        events.sort_by_key(|event| std::cmp::Reverse(event.occurred()));
        events.truncate(self.reading.page);
        let kept = herald_wire::validators(response);
        Ok(Polled {
            events,
            etag: kept.etag,
            last_modified: kept.last_modified,
            ..Polled::default()
        })
    }

    fn event(
        &self,
        project: &str,
        entry: &Entry,
        answered_at: Option<Timestamp>,
    ) -> Result<Option<Event>, SourceError> {
        let own = entry.time();
        let Some(occurred) = own.or(answered_at) else {
            return Ok(None);
        };
        let link = entry
            .written_link()
            .filter(|link| herald_core::web_url(link))
            .map(ToOwned::to_owned);
        let title = entry.title().map(titled).unwrap_or_default();
        let named = entry
            .id()
            .filter(|id| !id.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| link.clone())
            .unwrap_or_else(|| {
                let date = own.map(|own| own.to_string()).unwrap_or_default();
                digest(&format!("{title}\n{date}"))
            });
        let body = entry
            .body()
            .map(|text| within(&html(text), self.reading.parse));
        let title = if title.is_empty() {
            link.clone().unwrap_or_else(|| project.to_owned())
        } else {
            title
        };
        let draft = Draft {
            identity: format!("{}#{named}", self.url),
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
        Event::normalise(draft)
            .map(Some)
            .map_err(|problem| SourceError::Invalid {
                what: WHAT,
                problem,
            })
    }
}
/// The project a feed at `url` that names no title announces as: its
/// host, or the URL itself where it names none.
pub(crate) fn untitled(url: &str) -> String {
    Address::parse(url).map_or_else(|| url.to_owned(), |url| url.host().to_owned())
}
