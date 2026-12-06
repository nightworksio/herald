//! herald's email destination (ADR-0094).
//!
//! It writes each part of an announcement as one RFC 5322 message: a date, a
//! sender, the recipients the config names, a one-line subject, an id made
//! from the announcement's marker, the id of the thread's first message that
//! a later part replies to, and its body as plain text with an HTML
//! alternative, in the quoted-printable encoding. Every address and display
//! name comes from the config, parsed as it loads; the only text of an
//! announcement in a header is the subject, whose control characters are
//! removed and which is written as encoded-words where it is not plain
//! ASCII. A blind copy's address stands in the envelope alone.
//!
//! Amazon SES carries each message whole, by `SendEmail` of its API version
//! 2, each request signed with AWS Signature Version 4 to the region's
//! endpoint alone, the recipients beside the message and tracking off.
//! Mailgun carries it whole too, by `messages.mime` to its region's host
//! alone, the recipients beside the message and tracking off. Gmail and
//! Microsoft Graph carry it whole with a token held in memory alone, and
//! read its recipients from its fields: a route's blind copies go to them
//! as `blind_copies` says, or are refused. Postmark and Resend take a
//! message's parts, not the message: each writes the message itself from
//! the subject, the bodies, the addresses and herald's own header fields.
//! Postmark threads no message and is sent each with tracking off; on
//! Resend a later part replies to the Message-ID Resend gave the first,
//! read back after it is sent, and tracking is the sending domain's
//! setting, which no message can turn off.

mod address;
mod body;
mod config;
mod copies;
mod declared;
mod email;
mod first_run;
mod gmail;
mod graph;
mod header;
mod mailgun;
mod message;
mod options;
mod parts;
mod postmark;
mod reach;
mod resend;
mod ses;
mod smtp;
mod stand_ins;

pub use address::{ADDRESS_MOST, AddrSpec, LABEL_MOST, LOCAL_MOST, Mailbox, NAME_MOST, Unparsed};
pub use body::QUOTED_LINE;
pub use config::{DELEGATED_NOTE, EmailKind, FEWEST_BYTES, GRAPH_NOTE, HEADER_NOTE, KIND};
pub use copies::{Copying, Mailing};
pub use email::{Addressing, Carrier, Email, MARKUP, UNCHECKED, profile};
pub use gmail::{GMAIL_BYTES, Gmail, Grant, SEND_SCOPE};
pub use graph::{GRAPH_BYTES, GRAPH_MOST, Graph, Registered};
pub use header::{ENCODED_LINE, ENCODED_WORD, LINE};
pub use mailgun::{MAILGUN_BYTES, Mailgun, hosted};
pub use message::{
    AUTO_SUBMITTED, BOUNDARY, Letter, List, MOST_BYTES, MOST_RECIPIENTS, MessageId, Oversized,
    Position, Recipients, Unrecipiented, Written, subject_line,
};
pub use options::{
    Addresses, BlindCopies, DestinationOptions, GraphCloud, RouteOptions, SmtpAuth, SmtpOauth,
    SmtpTls, Transport,
};
pub use parts::{Parts, parental};
pub use postmark::{POSTMARK_BYTES, POSTMARK_NOTE, POSTMARK_RECIPIENTS, POSTMARK_URL, Postmark};
pub use resend::{RESEND_BYTES, RESEND_NOTE, RESEND_RECIPIENTS, RESEND_URL, Resend};
pub use ses::{Credentials, SES_BYTES, SES_RECIPIENTS, Ses, regional};
pub use smtp::{
    Act, Auth, EXCHANGE, Errand, Garbled, INJECTED, LINE_MOST, Login, MAIL_SCOPE, Oauth,
    REPLY_LINES, REPLY_MOST, Replies, Reply, SEND_AS_APP_NOTE, SMTP, SMTP_BYTES, SMTPUTF8,
    STRIPPED, Session, Smtp, USERNAME_MOST, port, stuffed,
};
