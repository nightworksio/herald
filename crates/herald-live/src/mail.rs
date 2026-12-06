use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use serde_json::Value;

use crate::check::{Failure, ensure};
use crate::env::Env;
use crate::events::{Action, SOURCE, Stamp, announce, notes};
use crate::google::ServiceAccount;
use crate::herald::{Given, Herald, Place};
use crate::http::Api;
use crate::wait::{SETTLE, eventually};

/// The service account that reads the test mailboxes, by domain-wide
/// delegation with `gmail.readonly` alone.
pub(crate) const ACCOUNT: &str = "HERALD_LIVE_MAILBOX_ACCOUNT";
/// Its private key, the PEM its key file's `private_key` holds.
pub(crate) const KEY: &str = "HERALD_LIVE_MAILBOX_KEY";
/// The address each message is written to, a mailbox of the account's
/// Workspace, a `+tag` after its user allowed.
pub(crate) const TO: &str = "HERALD_LIVE_MAIL_TO";
/// The address written in each message's `Cc`.
pub(crate) const CC: &str = "HERALD_LIVE_MAIL_CC";
/// The address each message goes to unnamed: a mailbox of the account's
/// Workspace other than [`TO`]'s.
pub(crate) const BCC: &str = "HERALD_LIVE_MAIL_BCC";

const GMAIL: &str = "https://gmail.googleapis.com/gmail/v1/users";
const READ_ONLY: &str = "https://www.googleapis.com/auth/gmail.readonly";
/// The most messages one search reads.
const SEARCHED: &str = "20";

/// Whom a check's messages go to.
pub(crate) struct Recipients {
    pub(crate) to: String,
    pub(crate) cc: String,
    pub(crate) bcc: Option<String>,
}

impl Recipients {
    pub(crate) fn of(env: &Env, blind: bool) -> Result<Self, Failure> {
        let bcc = if blind {
            Some(env.var(BCC)?.to_owned())
        } else {
            None
        };
        let recipients = Self {
            to: env.var(TO)?.to_owned(),
            cc: env.var(CC)?.to_owned(),
            bcc,
        };
        if let Some(bcc) = &recipients.bcc {
            ensure(user(bcc) != user(&recipients.to), || {
                format!(
                    "{BCC} must be a mailbox other than {TO}'s, or a blind copy delivered proves nothing"
                )
            })?;
        }
        Ok(recipients)
    }

    /// The route keys naming them, as herald.toml writes them.
    pub(crate) fn keys(&self) -> String {
        let bcc = self
            .bcc
            .as_ref()
            .map(|bcc| format!("bcc = [\"{bcc}\"]\n"))
            .unwrap_or_default();
        format!("to = [\"{}\"]\ncc = [\"{}\"]\n{bcc}", self.to, self.cc)
    }
}

/// A config announcing each release of the crafted source by email, through
/// the destination whose transport keys are `keys`, to `recipients`, at most
/// `max_bytes` a message.
pub(crate) fn config(keys: &str, max_bytes: u32, route: &str, recipients: &Recipients) -> String {
    format!(
        r#"version = 1

[store]
kind = "sqlite"
path = "herald.sqlite"

[destinations.mail]
kind = "email"
max_bytes = {max_bytes}
{keys}{SOURCE}
[templates.live]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"

[[routes]]
id = "{route}"
sources = ["live"]
kinds = ["release"]
destination = "mail"
template = "live"
{}"#,
        recipients.keys()
    )
}

/// How one announcement is sent by email: the destination's transport keys,
/// at most how many bytes a message, to whom, and how many paragraphs of
/// notes.
pub(crate) struct Sending<'a> {
    pub(crate) keys: &'a str,
    pub(crate) max_bytes: u32,
    pub(crate) recipients: &'a Recipients,
    pub(crate) paragraphs: usize,
}

/// The most bytes a message holds where herald's own default stands.
pub(crate) const DEFAULT_BYTES: u32 = 262_144;

/// `stamp`'s release announced as `sending` says, herald given `given`.
pub(crate) fn announced(
    env: &Env,
    stamp: &Stamp,
    sending: &Sending<'_>,
    given: &[Given<'_>],
) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let place = Place::new(&config(
        sending.keys,
        sending.max_bytes,
        &stamp.word(),
        sending.recipients,
    ))?;
    announce(
        &herald,
        &place,
        (stamp, Action::Published, &notes("Line", sending.paragraphs)),
        given,
    )
    .map(|_| ())
}

/// The mailbox an address delivers to: the address less any `+tag`.
fn user(address: &str) -> String {
    match address.split_once('@') {
        Some((local, domain)) => {
            let user = local.split_once('+').map_or(local, |(user, _)| user);
            format!(
                "{}@{}",
                user.to_ascii_lowercase(),
                domain.to_ascii_lowercase()
            )
        }
        None => address.to_ascii_lowercase(),
    }
}

/// The most bytes herald writes into one message where an announcement is
/// to be cut in two: few enough that [`TWO_PART_PARAGRAPHS`] paragraphs take
/// two messages.
pub(crate) const TWO_PART_BYTES: u32 = 100_000;
/// How many paragraphs the notes hold where an announcement is to be cut in
/// two.
pub(crate) const TWO_PART_PARAGRAPHS: usize = 20;

/// A two-part announcement sent by the destination whose transport keys are
/// `keys`, to the mailboxes with a blind copy: delivered, the second part
/// threaded under the first, To and Cc as written and no Bcc anywhere.
pub(crate) fn two_parts_with_a_blind_copy(
    env: &Env,
    keys: &str,
    given: &[Given<'_>],
) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let recipients = Recipients::of(env, true)?;
    let sending = Sending {
        keys,
        max_bytes: TWO_PART_BYTES,
        recipients: &recipients,
        paragraphs: TWO_PART_PARAGRAPHS,
    };
    announced(env, &stamp, &sending, given)?;
    received(env, &stamp, &recipients, 2).map(|_| ())
}

/// `herald doctor --online --post` through the destination whose transport
/// keys are `keys`: its test message, naming the route, reaches the To
/// mailbox.
pub(crate) fn doctored(env: &Env, keys: &str, given: &[Given<'_>]) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let word = stamp.word();
    let recipients = Recipients::of(env, false)?;
    let place = Place::new(&config(keys, DEFAULT_BYTES, &word, &recipients))?;
    Herald::of(env)?
        .run(&place, &["doctor", "--online", "--post"], given)?
        .succeeded("doctor --online --post")?;
    Mailbox::of(env, &recipients.to)?
        .delivered(&word, 1)
        .map(|_| ())
}

/// One message as a mailbox holds it.
pub(crate) struct Mail {
    headers: Vec<(String, String)>,
}

impl Mail {
    fn parse(raw: &str) -> Self {
        let head = raw
            .split_once("\r\n\r\n")
            .or_else(|| raw.split_once("\n\n"))
            .map_or(raw, |(head, _)| head);
        let mut headers: Vec<(String, String)> = Vec::new();
        for line in head.lines() {
            if line.starts_with([' ', '\t']) {
                if let Some((_, value)) = headers.last_mut() {
                    value.push(' ');
                    value.push_str(line.trim());
                }
            } else if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_owned(), value.trim().to_owned()));
            }
        }
        Self { headers }
    }

    /// The first field named `name`, ignoring case.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A Workspace mailbox, read through the Gmail API.
pub(crate) struct Mailbox {
    api: Api,
    user: String,
}

impl Mailbox {
    /// The mailbox `address` delivers to, read with the env's account.
    pub(crate) fn of(env: &Env, address: &str) -> Result<Self, Failure> {
        let account = ServiceAccount {
            address: env.var(ACCOUNT)?.to_owned(),
            key: env.secret(KEY)?,
        };
        let user = user(address);
        let token = account.token(&user, READ_ONLY)?;
        Ok(Self {
            api: Api::new(GMAIL)?.bearer(&token)?,
            user,
        })
    }

    /// Every message of the last day, spam and trash included, whose
    /// subject holds `word`.
    pub(crate) fn holding(&self, word: &str) -> Result<Vec<Mail>, Failure> {
        let query = format!("in:anywhere newer_than:1d \"{word}\"");
        let listed = self
            .api
            .get(
                &format!("/{}/messages", self.user),
                &[("q", &query), ("maxResults", SEARCHED)],
            )?
            .ok()?
            .json()?;
        let ids: Vec<String> = listed
            .pointer("/messages")
            .and_then(Value::as_array)
            .map(|found| {
                found
                    .iter()
                    .filter_map(|message| {
                        message
                            .pointer("/id")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut held = Vec::new();
        for id in ids {
            let message = self
                .api
                .get(
                    &format!("/{}/messages/{id}", self.user),
                    &[("format", "raw")],
                )?
                .ok()?
                .json()?;
            let raw = message
                .pointer("/raw")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim_end_matches('=');
            let bytes = URL_SAFE_NO_PAD.decode(raw).map_err(|error| {
                Failure::new(format!(
                    "Gmail's raw message {id} is not base64url: {error}"
                ))
            })?;
            let mail = Mail::parse(&String::from_utf8_lossy(&bytes));
            if mail
                .header("Subject")
                .is_some_and(|subject| subject.contains(word))
            {
                held.push(mail);
            }
        }
        Ok(held)
    }

    /// At least `parts` messages holding `word`, once they arrive.
    pub(crate) fn delivered(&self, word: &str, parts: usize) -> Result<Vec<Mail>, Failure> {
        eventually(
            SETTLE,
            &format!("{parts} messages of {word} in {}", self.user),
            || {
                let held = self.holding(word)?;
                Ok((held.len() >= parts).then_some(held))
            },
        )
    }
}

/// That `stamp`'s announcement reached its recipients as at least `parts`
/// messages: each naming its To and Cc as written and no Bcc, each part
/// after the first a reply to the first, and where there is a blind copy,
/// the blind copy delivered and naming no Bcc either.
pub(crate) fn received(
    env: &Env,
    stamp: &Stamp,
    recipients: &Recipients,
    parts: usize,
) -> Result<Vec<Mail>, Failure> {
    let word = stamp.word();
    let mut held = Mailbox::of(env, &recipients.to)?.delivered(&word, parts)?;
    held.sort_by_key(|mail| mail.header("In-Reply-To").is_some());
    for mail in &held {
        ensure(
            mail.header("To")
                .is_some_and(|to| to.contains(&recipients.to)),
            || {
                format!(
                    "a message of {word} is written to {:?}, not {}",
                    mail.header("To"),
                    recipients.to
                )
            },
        )?;
        ensure(
            mail.header("Cc")
                .is_some_and(|cc| cc.contains(&recipients.cc)),
            || {
                format!(
                    "a message of {word} names Cc {:?}, not {}",
                    mail.header("Cc"),
                    recipients.cc
                )
            },
        )?;
        ensure(mail.header("Bcc").is_none(), || {
            format!(
                "a message of {word} shows its blind copies: Bcc: {:?}",
                mail.header("Bcc")
            )
        })?;
    }
    if parts > 1 {
        let first = held
            .first()
            .and_then(|mail| mail.header("Message-ID"))
            .ok_or_else(|| {
                Failure::new(format!("the first message of {word} has no Message-ID"))
            })?;
        for later in held.iter().skip(1) {
            ensure(later.header("In-Reply-To") == Some(first), || {
                format!(
                    "a later part of {word} replies to {:?}, not the first part {first}",
                    later.header("In-Reply-To")
                )
            })?;
            ensure(
                later
                    .header("References")
                    .is_some_and(|chain| chain.contains(first)),
                || {
                    format!(
                        "a later part of {word} names References {:?}, without the first part {first}",
                        later.header("References")
                    )
                },
            )?;
        }
    }
    if let Some(bcc) = &recipients.bcc {
        let blind = Mailbox::of(env, bcc)?.delivered(&word, 1)?;
        for mail in &blind {
            ensure(mail.header("Bcc").is_none(), || {
                format!(
                    "the blind copy of {word} shows Bcc: {:?}",
                    mail.header("Bcc")
                )
            })?;
        }
    }
    Ok(held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tagged_address_delivers_to_its_user() {
        assert_eq!(user("Live+To@Example.org"), "live@example.org");
        assert_eq!(user("live@example.org"), "live@example.org");
    }

    #[test]
    fn a_message_s_folded_headers_are_unfolded() {
        let mail = Mail::parse("Subject: one\r\n two\r\nTo: a@b\r\n\r\nbody\r\n");
        assert_eq!(mail.header("subject"), Some("one two"));
        assert_eq!(mail.header("To"), Some("a@b"));
        assert_eq!(mail.header("Bcc"), None);
    }

    #[test]
    fn a_blind_copy_to_the_same_mailbox_is_refused() {
        let env = Env::of(
            [
                (TO, "live+to@example.org"),
                (CC, "cc@example.org"),
                (BCC, "live+bcc@example.org"),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned())),
        );
        assert!(Recipients::of(&env, true).is_err());
        let open = Recipients::of(&env, false).unwrap();
        assert_eq!(
            open.keys(),
            "to = [\"live+to@example.org\"]\ncc = [\"cc@example.org\"]\n"
        );
    }
}
