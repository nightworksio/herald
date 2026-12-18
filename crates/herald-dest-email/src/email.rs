use herald_core::{
    Announcement, Bullet, Candidate, Declined, Emphases, Escape, Features, Fences, Heading, Limits,
    Links, Marker, Markup, Measure, MentionStyle, Pins, Profile, Sent, Step, Symbols, Text,
    Threads, Waits, safe_url, web_url,
};
use herald_kinds::{Probe, Probing, Signing};
use herald_ports::{Base, Unread};
use jiff::Timestamp;
use lunarlight_http::{DynHttp, Response};
use lunarlight_mail::{Address, Mailbox, Message, MessageId, Recipients, Written};
use lunarlight_socket::Dial;
use lunarlight_xml as xml;

use crate::address::unparsed;
use crate::copies::{Copying, Mailing, alone};
use crate::gmail::{self, Gmail};
use crate::graph::{self, Graph};
use crate::mailgun::{self, Mailgun};
use crate::message::{Letter, List, Position, message_id, oversized};
use crate::options::Transport;
use crate::postmark::{self, Postmark};
use crate::resend::{self, Resend};
use crate::ses::{self, Ses};
use crate::smtp::Smtp;

/// Email, as herald names it.
pub(crate) const EMAIL: &str = "Email";

/// An email's bodies: plain text, each link spelled out, beside the
/// sanitised HTML of the same text, whose links lead to the web or mail
/// alone and show their URLs (ADR-0094).
pub const MARKUP: Markup = Markup {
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
    html: true,
    pills: None,
};

/// The longest subject, in bytes.
const TITLE: usize = 256;

/// The longest error name herald repeats.
const NAMED: usize = 64;

/// Why herald cannot check who may read what a route mails.
pub const UNCHECKED: &str = "herald cannot ask who reads the addresses a route mails; say vouch_unchecked = true on the route where only those meant to may read them";

/// What an email destination can do with messages of at most `most`
/// bytes: send each part as a message, every later part a reply to the
/// first; nothing it sent is edited, pinned or read back. No part's text is
/// longer than its message; whether a part fits is told by writing its
/// message ([`Email::fits`]).
#[must_use]
pub const fn profile(most: usize) -> Profile {
    Profile {
        markup: MARKUP,
        measure: Measure::Bytes,
        limits: Limits {
            title: TITLE,
            text: most,
            followup: most,
            thread_name: TITLE,
        },
        features: Features {
            threads: Threads::Replies,
            crosspost: false,
            pins: Pins::None,
            reads_back: false,
            edits: false,
            mentions: MentionStyle::None,
            people: true,
            interactions: false,
        },
        symbols: Symbols::DEFAULT,
    }
}

/// Who a destination's messages are from, whom each goes to, and how
/// long one may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addressing {
    /// Who each message is from.
    pub from: Mailbox,
    /// Where replies go, where not to `from`.
    pub reply_to: Option<Mailbox>,
    /// Whom each message goes to.
    pub recipients: Recipients,
    /// The most bytes of a message.
    pub most: usize,
}

/// The provider carrying each message whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carrier {
    /// Amazon SES.
    Ses(Box<Ses>),
    /// Mailgun.
    Mailgun(Mailgun),
    /// Gmail.
    Gmail(Box<Gmail>),
    /// Microsoft Graph.
    Graph(Box<Graph>),
    /// Postmark, which writes the message from its parts.
    Postmark(Postmark),
    /// Resend, which writes the message from its parts.
    Resend(Resend),
    /// An SMTP server.
    Smtp(Box<Smtp>),
}

impl From<Smtp> for Carrier {
    fn from(smtp: Smtp) -> Self {
        Self::Smtp(Box::new(smtp))
    }
}

impl From<Postmark> for Carrier {
    fn from(postmark: Postmark) -> Self {
        Self::Postmark(postmark)
    }
}

impl From<Resend> for Carrier {
    fn from(resend: Resend) -> Self {
        Self::Resend(resend)
    }
}

impl From<Gmail> for Carrier {
    fn from(gmail: Gmail) -> Self {
        Self::Gmail(Box::new(gmail))
    }
}

impl From<Graph> for Carrier {
    fn from(graph: Graph) -> Self {
        Self::Graph(Box::new(graph))
    }
}

impl From<Ses> for Carrier {
    fn from(ses: Ses) -> Self {
        Self::Ses(Box::new(ses))
    }
}

impl From<Mailgun> for Carrier {
    fn from(mailgun: Mailgun) -> Self {
        Self::Mailgun(mailgun)
    }
}

impl Carrier {
    /// What its requests reach, and nothing else.
    #[must_use]
    pub fn base(&self) -> Base<'_> {
        match self {
            Self::Ses(ses) => Base::At(ses.url()),
            Self::Mailgun(mailgun) => Base::At(mailgun.url()),
            Self::Gmail(gmail) => Base::Among(gmail.bases()),
            Self::Graph(graph) => Base::Among(graph.bases()),
            Self::Postmark(postmark) => Base::At(postmark.url()),
            Self::Resend(resend) => Base::At(resend.url()),
            Self::Smtp(smtp) => Base::Among(smtp.bases()),
        }
    }

    /// The host and port its connections reach and how each opens, where
    /// it sends over its own.
    #[must_use]
    pub fn streams_to(&self) -> Option<Dial> {
        match self {
            Self::Smtp(smtp) => smtp.to(),
            _ => None,
        }
    }

    /// The transport it is.
    #[must_use]
    pub const fn transport(&self) -> Transport {
        match self {
            Self::Ses(_) => Transport::Ses,
            Self::Mailgun(_) => Transport::Mailgun,
            Self::Gmail(_) => Transport::Gmail,
            Self::Graph(_) => Transport::Graph,
            Self::Postmark(_) => Transport::Postmark,
            Self::Resend(_) => Transport::Resend,
            Self::Smtp(_) => Transport::Smtp,
        }
    }

    /// The message a later part replies to: `root`, the first part's id
    /// herald gave it, or, through a provider that writes the message from
    /// its parts, `parent`, the Message-ID that provider gave the first,
    /// which Postmark is never told.
    const fn replying<'a>(
        &self,
        root: Option<&'a MessageId>,
        parent: Option<&'a MessageId>,
    ) -> Option<&'a MessageId> {
        match self {
            Self::Postmark(_) => None,
            Self::Resend(_) => parent,
            _ => root,
        }
    }

    /// Sends the message `ready` holds, of at most `most` bytes, as
    /// `signing` says, or its parts where its provider writes the message,
    /// once for the key `key` where it takes one, and reads the answer.
    async fn send(
        &self,
        http: &dyn DynHttp,
        (ready, most): (&Ready<'_>, usize),
        key: &str,
        signing: Signing<'_>,
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let (message, now) = (&ready.message, signing.now);
        match self {
            Self::Smtp(smtp) => {
                smtp.send(
                    (http, signing.streams),
                    (&ready.written, &ready.mailing.reaches),
                    (signing.signer, now),
                    waits,
                )
                .await
            }
            Self::Ses(ses) => ses.send(http, (message, most), now, waits).await,
            Self::Mailgun(mailgun) => mailgun.send(http, (message, most), waits).await,
            Self::Gmail(gmail) => {
                gmail
                    .send(http, (message, most), (signing.signer, now), waits)
                    .await
            }
            Self::Graph(graph) => graph.send(http, (message, most), now, waits).await,
            Self::Postmark(postmark) => postmark.send(http, message, waits).await,
            Self::Resend(resend) => resend.send(http, (message, key), waits).await,
        }
    }

    /// What its provider says, asked at `now` and signed through `signer`
    /// where it signs, of itself and of `domain`, the domain messages are
    /// sent from, sending nothing.
    pub(crate) async fn probe(
        &self,
        http: &dyn DynHttp,
        probing: Probing<'_>,
        domain: &str,
    ) -> Vec<Probe> {
        let (signer, now) = (probing.signer, probing.now);
        match self {
            Self::Ses(ses) => ses.probe(http, now).await,
            Self::Mailgun(mailgun) => mailgun.probe(http).await,
            Self::Gmail(gmail) => vec![gmail.probe(http, signer, now).await],
            Self::Graph(graph) => vec![graph.probe(http).await],
            Self::Postmark(postmark) => postmark.probe(http).await,
            Self::Resend(resend) => resend.probe(http, domain).await,
            Self::Smtp(smtp) => vec![smtp.probe((http, probing.streams), (signer, now)).await],
        }
    }

    /// Whether `answer`, a client error, is its provider's own.
    pub(crate) fn declines(&self, answer: &Response) -> bool {
        match self {
            Self::Ses(_) => ses::declines(answer),
            Self::Mailgun(_) => mailgun::declines(answer),
            Self::Gmail(_) => gmail::declines(answer),
            Self::Graph(_) => graph::declines(answer),
            Self::Postmark(_) => postmark::declines(answer),
            Self::Resend(_) => resend::declines(answer),
            Self::Smtp(_) => false,
        }
    }
}

/// One email destination, for one route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    addressing: Addressing,
    carrier: Carrier,
    mailings: Vec<Mailing>,
    waits: Waits,
}

impl Email {
    /// The destination mailing as `addressing` says through `carrier`.
    #[must_use]
    pub fn new(addressing: Addressing, carrier: impl Into<Carrier>) -> Self {
        let carrier = carrier.into();
        let mailings =
            Copying::Together.mailings(&addressing.recipients, carrier.transport().fields_alone());
        Self {
            addressing,
            carrier,
            mailings,
            waits: Waits::DEFAULT,
        }
    }

    /// The destination, sending each step's recipients its messages as
    /// `copying` says.
    #[must_use]
    pub fn copying(self, copying: Copying) -> Self {
        let mailings = copying.mailings(
            &self.addressing.recipients,
            self.carrier.transport().fields_alone(),
        );
        Self { mailings, ..self }
    }

    /// The messages each step sends.
    #[must_use]
    pub fn mailings(&self) -> &[Mailing] {
        &self.mailings
    }

    /// The destination, waiting `waits` where its transport names no wait.
    #[must_use]
    pub fn waiting(self, waits: Waits) -> Self {
        Self { waits, ..self }
    }

    /// What its `Http` may reach: its transport's endpoint alone
    /// (ADR-0007).
    #[must_use]
    pub fn base(&self) -> Base<'_> {
        self.carrier.base()
    }

    /// What it can do.
    #[must_use]
    pub const fn profile(&self) -> Profile {
        profile(self.addressing.most)
    }

    /// Whether `candidate` fits each message a step of it sends: each
    /// written whole, a later part's id as long as any later part's can be,
    /// within the route's most bytes (ADR-0137).
    #[must_use]
    pub fn fits(&self, candidate: Candidate<'_>) -> bool {
        let part = if candidate.first { 0 } else { u32::MAX };
        let (text, html) = bodies(Some(candidate.text), part, candidate.link);
        let Ok(ids) = self.ids(&candidate.marks.announcement, part) else {
            return false;
        };
        let writing = Writing {
            subject: candidate.title,
            text: &text,
            html: html.as_deref(),
            ids: (&ids.0, &ids.1),
            part,
            date: Timestamp::UNIX_EPOCH,
        };
        self.mailings.iter().all(|mailing| {
            self.letter(mailing, &writing)
                .written(self.addressing.most)
                .is_ok()
        })
    }

    /// The id of the first part of the announcement `marker` marks, and
    /// of its part `part`.
    ///
    /// # Errors
    ///
    /// Where the marker writes no id.
    fn ids(
        &self,
        marker: &Marker,
        part: u32,
    ) -> Result<(MessageId, MessageId), lunarlight_mail::Error> {
        let from = self.addressing.from.address();
        Ok((
            message_id(marker, 0, from)?,
            message_id(marker, usize::try_from(part).unwrap_or(usize::MAX), from)?,
        ))
    }

    /// The message `writing` says, to the recipients of `mailing`.
    fn letter<'a>(&'a self, mailing: &'a Mailing, writing: &Writing<'a>) -> Letter<'a> {
        Letter {
            from: &self.addressing.from,
            reply_to: self.addressing.reply_to.as_ref(),
            recipients: &mailing.recipients,
            subject: writing.subject,
            text: writing.text,
            html: writing.html,
            id: writing.ids.1,
            replying: (writing.part > 0).then_some(writing.ids.0),
            date: writing.date,
            blind: mailing.blind,
        }
    }

    /// Its transport.
    #[must_use]
    pub const fn carrier(&self) -> &Carrier {
        &self.carrier
    }

    /// What its provider says, asked as `probing` says, of itself and of
    /// the domain messages are sent from, sending nothing.
    pub(crate) async fn probe(&self, http: &dyn DynHttp, probing: Probing<'_>) -> Vec<Probe> {
        self.carrier
            .probe(http, probing, self.addressing.from.address().domain())
            .await
    }

    /// Sends `step` of `announcement`, written and signed as `signing`
    /// says, as each of its messages, and reads the answers; through a
    /// provider that writes the message from its parts, a later part
    /// replies to `thread`, the Message-ID it gave the first, where one was
    /// read back. Where one fails after another was sent, nothing more is
    /// sent, and the refusal names, by place, those who received it and
    /// those who missed it.
    ///
    /// # Errors
    ///
    /// When the request of its first message got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        step: &Step,
        announcement: &Announcement,
        signing: Signing<'_>,
        thread: Option<&str>,
    ) -> Result<Sent, Unread> {
        let part = match step {
            Step::Post => 0,
            Step::Chunk(index) => *index,
            other => return Ok(Sent::Refused(cannot(other).to_string())),
        };
        let (text, html) = bodies(announcement.part(part), part, announcement.link.as_deref());
        let marker = &announcement.marks.announcement;
        let ids = match self.ids(marker, part) {
            Ok(ids) => ids,
            Err(error) => return Ok(Sent::Refused(error.to_string())),
        };
        let writing = Writing {
            subject: announcement.title.plain(),
            text: &text,
            html: html.as_deref(),
            ids: (&ids.0, &ids.1),
            part,
            date: signing.now,
        };
        let parent = thread
            .filter(|_| part > 0)
            .and_then(|thread| MessageId::parse(thread).ok());
        let mentioned = match mentioned(announcement) {
            Ok(mentioned) => mentioned,
            Err(why) => return Ok(Sent::Refused(why)),
        };
        let mut written = Vec::with_capacity(self.mailings.len() + mentioned.len());
        for mailing in self.mailings.iter().chain(&mentioned) {
            if self.carrier.transport().fields_alone()
                && !mailing.blind
                && !mailing.recipients.bcc().is_empty()
            {
                return Ok(Sent::Refused(UNNAMED_BLIND.to_owned()));
            }
            let letter = self.letter(mailing, &writing);
            let letter = Letter {
                replying: self.carrier.replying(letter.replying, parent.as_ref()),
                ..letter
            };
            let ready = letter.message().and_then(|message| {
                let written = message.written(self.addressing.most)?;
                Ok(Ready {
                    message,
                    written,
                    mailing,
                })
            });
            match ready {
                Ok(ready) => written.push(ready),
                Err(error) => return Ok(Sent::Refused(oversized(&error))),
            }
        }
        let mut landed = None;
        for (at, ready) in written.iter().enumerate() {
            let key = format!("{marker}.{part}.{at}");
            let sent = self
                .carrier
                .send(
                    http,
                    (ready, self.addressing.most),
                    &key,
                    signing,
                    self.waits,
                )
                .await;
            let why = match sent {
                Ok(Sent::Landed(facts)) => {
                    landed.get_or_insert(facts);
                    continue;
                }
                failed if at == 0 => return failed,
                Ok(Sent::RetryAfter(wait)) => {
                    format!("its provider asked herald to wait {wait:#}")
                }
                Ok(Sent::Refused(why)) => why,
                Err(error) => error.to_string(),
            };
            return Ok(Sent::Refused(stopped(&written, at, &why)));
        }
        Ok(Sent::Landed(landed.unwrap_or_default()))
    }
}

/// A message to each person `announcement` mentions, mailed apart from the
/// route's recipients (ADR-0115).
fn mentioned(announcement: &Announcement) -> Result<Vec<Mailing>, String> {
    announcement
        .mentioned
        .iter()
        .enumerate()
        .map(|(at, address)| {
            let unmailed = |why: lunarlight_mail::Error| {
                format!(
                    "the person mentions.people names cannot be mailed: {}",
                    unparsed(&why)
                )
            };
            let mailbox =
                Mailbox::new(None, Address::parse(address).map_err(unmailed)?).map_err(unmailed)?;
            let recipients = alone(List::Mentioned, &mailbox)
                .ok_or_else(|| "the person mentions.people names cannot be mailed".to_owned())?;
            Ok(Mailing {
                recipients,
                blind: false,
                reaches: vec![Position {
                    list: List::Mentioned,
                    at,
                }],
            })
        })
        .collect()
}

/// A message of a step, ready to send: the message, as it is written,
/// and whom it goes to.
struct Ready<'a> {
    /// The message.
    message: Message,
    /// The message as it is written.
    written: Written,
    /// Whom it goes to.
    mailing: &'a Mailing,
}

/// What each message of a part says beside whom it goes to.
struct Writing<'a> {
    /// Its subject.
    subject: &'a str,
    /// Its plain-text body.
    text: &'a str,
    /// Its HTML body, where it has one.
    html: Option<&'a str>,
    /// The id of the announcement's first message, and its own.
    ids: (&'a MessageId, &'a MessageId),
    /// Which part it is.
    part: u32,
    /// When it is written.
    date: Timestamp,
}

/// Why a message naming a blind copy in no field is not sent through a
/// transport that reads its recipients from its fields alone.
const UNNAMED_BLIND: &str = "the route names bcc, which this transport sends only where a field names it; set blind_copies on the destination";

/// Why a step stopped at its message `at`, for `why`, naming each
/// recipient of the messages before it as reached and every later one as
/// missed, by place alone.
fn stopped(written: &[Ready<'_>], at: usize, why: &str) -> String {
    let places = |mailings: &[Ready<'_>]| {
        let places: Vec<String> = mailings
            .iter()
            .flat_map(|ready| &ready.mailing.reaches)
            .map(Position::to_string)
            .collect();
        places.join(", ")
    };
    let (before, after) = written.split_at(at);
    format!(
        "the step stopped after {at} of its {} messages, and sends no more: {} received it, {} \
         missed it; {why}",
        written.len(),
        places(before),
        places(after)
    )
}

/// What email cannot do of `step`.
const fn cannot(step: &Step) -> Declined {
    let what = match step {
        Step::Edit { .. } | Step::Delete(_) => "edit or delete a message once it is sent",
        Step::Crosspost => "crosspost",
        Step::Pin | Step::Unpin => "pin",
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
            "deliver to an inbox"
        }
        Step::OpenThread | Step::Rename(_) | Step::Post | Step::Chunk(_) => {
            "open or name a thread: a later part replies to the first"
        }
    };
    Declined::Cannot {
        platform: EMAIL,
        what,
    }
}

/// `text`, part `part` of an announcement leading to `link`, as its
/// message's plain text and HTML: the first part followed by the web link,
/// which the HTML links and shows.
fn bodies(text: Option<&Text>, part: u32, link: Option<&str>) -> (String, Option<String>) {
    let mut plain = text.map(|text| text.body().to_owned()).unwrap_or_default();
    let mut html = text.and_then(|text| text.html().map(str::to_owned));
    if let Some(link) = link.filter(|link| part == 0 && web_url(link)) {
        let safe = safe_url(link);
        let shown = xml::Escape::new()
            .attribute(&safe, xml::Quote::Double)
            .unwrap_or_default();
        appended(&mut plain, link);
        if let Some(html) = &mut html {
            appended(html, &format!("<p><a href=\"{shown}\">{shown}</a></p>"));
        }
    }
    (plain, html)
}

/// `line` after `body`, a blank line between them where `body` holds any.
fn appended(body: &mut String, line: &str) {
    if !body.is_empty() {
        body.push_str("\n\n");
    }
    body.push_str(line);
}

/// Whether herald repeats the error name `named` a provider answers with:
/// ASCII letters and digits alone, at most [`NAMED`].
pub(crate) fn repeatable(named: &str) -> bool {
    !named.is_empty()
        && named.len() <= NAMED
        && named.bytes().all(|byte| byte.is_ascii_alphanumeric())
}
