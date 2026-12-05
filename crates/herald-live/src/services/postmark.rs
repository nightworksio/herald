//! Postmark: doctor's test message, a two-part announcement with a blind
//! copy read back from the mailboxes, and a message Postmark says it sent
//! with opens and links untracked.

use serde_json::Value;

use crate::check::{Check, Failure, ensure};
use crate::env::Env;
use crate::events::Stamp;
use crate::herald::Given;
use crate::http::Api;
use crate::mail::{self, BCC, CC, Recipients, Sending, TO};
use crate::wait::{SETTLE, eventually};

/// The server token of the Postmark server the checks send through, which
/// also reads its outbound messages.
pub(crate) const TOKEN: &str = "HERALD_LIVE_POSTMARK_SERVER_TOKEN";
/// The address the checks send from, a sender signature or on a domain
/// Postmark verified.
pub(crate) const FROM: &str = "HERALD_LIVE_POSTMARK_FROM";

const API: &str = "https://api.postmarkapp.com";
/// How many of the newest outbound messages are searched for the check's.
const SEARCHED: &str = "50";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "postmark::doctor_posts_a_test_message",
        needs: &[TOKEN, FROM, TO, CC, mail::ACCOUNT, mail::KEY],
        run: |env| sent(env, mail::doctored),
    },
    Check {
        name: "postmark::a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[TOKEN, FROM, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: |env| sent(env, mail::two_parts_with_a_blind_copy),
    },
    Check {
        name: "postmark::a_message_is_sent_with_opens_and_links_untracked",
        needs: &[TOKEN, FROM, TO, CC],
        run: untracked,
    },
];

fn keys(env: &Env) -> Result<String, Failure> {
    Ok(format!(
        "transport = \"postmark\"\nfrom = \"herald live <{}>\"\nserver_token = {{ secret = \"{TOKEN}\" }}\n",
        env.var(FROM)?
    ))
}

fn sent(
    env: &Env,
    send: fn(&Env, &str, &[Given<'_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let token = env.secret(TOKEN)?;
    send(env, &keys(env)?, &[Given::secret(&token)])
}

fn untracked(env: &Env) -> Result<(), Failure> {
    let token = env.secret(TOKEN)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let recipients = Recipients::of(env, false)?;
    let keys = keys(env)?;
    let sending = Sending {
        keys: &keys,
        max_bytes: mail::DEFAULT_BYTES,
        recipients: &recipients,
        paragraphs: 1,
    };
    mail::announced(env, &stamp, &sending, &[Given::secret(&token)])?;
    let api = Api::new(API)?
        .header("x-postmark-server-token", token.expose())?
        .header("accept", "application/json")?;
    let id = eventually(
        SETTLE,
        "the message in Postmark's outbound messages",
        || {
            let listed = api
                .get(
                    "/messages/outbound",
                    &[
                        ("count", SEARCHED),
                        ("offset", "0"),
                        ("recipient", &recipients.to),
                    ],
                )?
                .ok()?
                .json()?;
            Ok(listed
                .pointer("/Messages")
                .and_then(Value::as_array)
                .and_then(|messages| {
                    messages.iter().find(|message| {
                        message
                            .pointer("/Subject")
                            .and_then(Value::as_str)
                            .is_some_and(|subject| subject.contains(&word))
                    })
                })
                .and_then(|message| message.pointer("/MessageID"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned))
        },
    )?;
    let details = api
        .get(&format!("/messages/outbound/{id}/details"), &[])?
        .ok()?
        .json()?;
    ensure(
        details.pointer("/TrackOpens").and_then(Value::as_bool) == Some(false),
        || {
            format!(
                "Postmark says the message {id} tracks opens: {}",
                details.pointer("/TrackOpens").unwrap_or(&Value::Null)
            )
        },
    )?;
    ensure(
        details.pointer("/TrackLinks").and_then(Value::as_str) == Some("None"),
        || {
            format!(
                "Postmark says the message {id} tracks links: {}",
                details.pointer("/TrackLinks").unwrap_or(&Value::Null)
            )
        },
    )
}
