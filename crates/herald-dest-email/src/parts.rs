//! A message as its parts, for a provider that writes the message itself
//! from them (ADR-0094 decision 4).

use crate::address::Mailbox;
use crate::message::{AUTO_SUBMITTED, Letter, subject_line};

/// The most bytes of a message id herald names a parent by: RFC 5322's
/// line, less the field's name.
const PARENT_MOST: usize = 900;

/// A message as its parts: whom it is from and to, its subject, its bodies
/// and the header fields herald writes beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// Who sends it, written as a mailbox.
    pub from: String,
    /// Where replies go, where not to `from`.
    pub reply_to: Option<String>,
    /// The mailboxes of its `To` field.
    pub to: Vec<String>,
    /// The mailboxes of its `Cc` field.
    pub cc: Vec<String>,
    /// The mailboxes it goes to unnamed in it.
    pub bcc: Vec<String>,
    /// Its subject, on one line.
    pub subject: String,
    /// Its plain-text body.
    pub text: String,
    /// Its HTML body, where it has one.
    pub html: Option<String>,
    /// Each header field herald writes beside them, by name and value.
    pub headers: Vec<(&'static str, String)>,
}

/// `mailbox` as a provider takes it among others: its name, where it has
/// one, as a quoted string, which needs no escape since a name holds no
/// quote, backslash or angle bracket ([`Mailbox::new`]).
fn written(mailbox: &Mailbox) -> String {
    match mailbox.name() {
        Some(name) => format!("\"{name}\" <{}>", mailbox.address()),
        None => mailbox.address().to_string(),
    }
}

/// Whether `id` is a message id herald names a parent by: `<`, printable
/// ASCII with no space and `>`, at most [`PARENT_MOST`] bytes.
#[must_use]
pub fn parental(id: &str) -> bool {
    id.len() <= PARENT_MOST
        && id.starts_with('<')
        && id.ends_with('>')
        && id.len() > 2
        && id.bytes().all(|byte| byte.is_ascii_graphic())
}

impl Letter<'_> {
    /// Its parts, replying to the message of the id `parent` where it is
    /// one herald names a parent by; herald's own id and its own parent's
    /// are not among them, since the provider writes the message.
    #[must_use]
    pub fn parts(&self, parent: Option<&str>) -> Parts {
        let mut headers = vec![("Auto-Submitted", AUTO_SUBMITTED.to_owned())];
        if let Some(parent) = parent.filter(|parent| parental(parent)) {
            headers.push(("In-Reply-To", parent.to_owned()));
            headers.push(("References", parent.to_owned()));
        }
        let listed = |mailboxes: &[Mailbox]| mailboxes.iter().map(written).collect();
        Parts {
            from: written(self.from),
            reply_to: self.reply_to.map(written),
            to: listed(self.recipients.to()),
            cc: listed(self.recipients.cc()),
            bcc: listed(self.recipients.bcc()),
            subject: subject_line(self.subject),
            text: self.text.to_owned(),
            html: self.html.map(str::to_owned),
            headers,
        }
    }
}
