use std::fmt;

use herald_core::Marker;
use jiff::Timestamp;
use lunarlight_mail::{Address, Error, Mailbox, Message, MessageId, Recipients, Written};

/// The most bytes of a message where the config bounds it no tighter.
pub const MOST_BYTES: usize = 262_144;
/// What an announcement's message says made it (RFC 3834 §5.2).
pub const AUTO_SUBMITTED: &str = "auto-generated";

/// One of a route's lists of recipients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    /// `to`.
    To,
    /// `cc`.
    Cc,
    /// `bcc`.
    Bcc,
    /// The person a route mentions by an attribute of its event, mailed
    /// apart (ADR-0115).
    Mentioned,
}

impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::To => "to",
            Self::Cc => "cc",
            Self::Bcc => "bcc",
            Self::Mentioned => "mentions.people",
        })
    }
}

/// A recipient by its place in a route's lists, as a key names it, such as
/// `cc[1]`; never by its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Its list.
    pub list: List,
    /// Its place in the list, from 0.
    pub at: usize,
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}]", self.list, self.at)
    }
}

impl From<lunarlight_mail::Position> for Position {
    fn from(place: lunarlight_mail::Position) -> Self {
        let list = match place.list() {
            lunarlight_mail::List::Cc => List::Cc,
            lunarlight_mail::List::Bcc => List::Bcc,
            _ => List::To,
        };
        Self {
            list,
            at: place.at(),
        }
    }
}

/// The id of part `part` of the announcement `marker` marks, sent from
/// `from`: `<marker@domain>` for the first part, `<marker.N@domain>` for
/// part N after it.
///
/// # Errors
///
/// Where the marker is no dot-atom, as an empty one is not.
pub fn message_id(marker: &Marker, part: usize, from: &Address) -> Result<MessageId, Error> {
    let left = match part {
        0 => marker.as_str().to_owned(),
        later => format!("{marker}.{later}"),
    };
    MessageId::new(&left, from.domain())
}

/// What a message says and whom it goes to.
#[derive(Debug, Clone, Copy)]
pub struct Letter<'a> {
    /// Who sends it.
    pub from: &'a Mailbox,
    /// Where replies go, where not to `from`.
    pub reply_to: Option<&'a Mailbox>,
    /// Whom it goes to.
    pub recipients: &'a Recipients,
    /// Its subject: a rendered title, made one line.
    pub subject: &'a str,
    /// Its plain-text body.
    pub text: &'a str,
    /// Its HTML body, written after the plain text as its alternative.
    pub html: Option<&'a str>,
    /// Its id.
    pub id: &'a MessageId,
    /// The message it replies to, a thread's first.
    pub replying: Option<&'a MessageId>,
    /// When it is written.
    pub date: Timestamp,
    /// Whether its `bcc` is written in a `Bcc` field, for a transport that
    /// reads a message's recipients from its fields alone.
    pub blind: bool,
}

impl Letter<'_> {
    /// The message: each field it writes stands once, its value from the
    /// config, herald's own constants, or the subject; `bcc` stands in no
    /// field unless it is [`Self::blind`]; it says an automaton wrote it
    /// (`Auto-Submitted`).
    ///
    /// # Errors
    ///
    /// Where a field herald adds is refused, which none is.
    pub fn message(&self) -> Result<Message, Error> {
        let mut message = Message::new(
            self.from.clone(),
            self.recipients.clone(),
            self.id.clone(),
            self.date,
        )
        .subject(self.subject)
        .text(self.text);
        if let Some(reply_to) = self.reply_to {
            message = message.reply_to(reply_to.clone());
        }
        if let Some(html) = self.html {
            message = message.html(html);
        }
        if let Some(parent) = self.replying {
            message = message.in_reply_to(parent.clone(), Vec::new());
        }
        if self.blind {
            message = message.bcc_written();
        }
        message.field("Auto-Submitted", AUTO_SUBMITTED)
    }

    /// The message as it is sent, at most `most` bytes.
    ///
    /// # Errors
    ///
    /// Where the message would be longer than `most` bytes.
    pub fn written(&self, most: usize) -> Result<Written, Error> {
        self.message()?.written(most)
    }
}

/// Why a message longer than its route allows is not sent, as herald says
/// it: how long it would be and how long it may be.
#[must_use]
pub fn oversized(error: &Error) -> String {
    match error.sizes() {
        Some((bytes, most)) => {
            format!("the message would be {bytes} bytes, more than the {most} its route allows")
        }
        None => error.to_string(),
    }
}
