//! Resend: an announcement sent through Resend's API, read back through
//! that API and from the mailboxes it went to.

use serde_json::Value;

use crate::check::{Check, Failure, ensure};
use crate::env::{Env, Secret};
use crate::events::Stamp;
use crate::herald::Given;
use crate::http::Api;
use crate::mail::{self, BCC, CC, Recipients, Sending, TO};
use crate::wait::{SETTLE, eventually};

/// A Resend API key with full access: sending, and reading sent emails.
pub(crate) const KEY: &str = "HERALD_LIVE_RESEND_API_KEY";
/// The address the checks send from, on a domain Resend verified.
pub(crate) const FROM: &str = "HERALD_LIVE_RESEND_FROM";

const API: &str = "https://api.resend.com";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "resend::an_email_is_read_back_through_resend",
        needs: &[KEY, FROM, TO, CC],
        run: read_back,
    },
    Check {
        name: "resend::a_two_part_announcement_threads_and_shows_no_bcc",
        needs: &[KEY, FROM, TO, CC, mail::ACCOUNT, mail::KEY],
        run: two_parts,
    },
    Check {
        name: "resend::a_blind_copy_is_delivered",
        needs: &[KEY, FROM, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: blind_copy,
    },
];

/// The destination's keys: Resend, from `from`.
fn keys(from: &str) -> String {
    format!(
        "transport = \"resend\"\napi_key = {{ secret = \"{KEY}\" }}\nfrom = \"herald live <{from}>\"\n"
    )
}

/// `stamp`'s release announced by Resend to `recipients`.
fn sent(
    env: &Env,
    stamp: &Stamp,
    recipients: &Recipients,
    paragraphs: usize,
) -> Result<Secret, Failure> {
    let key = env.secret(KEY)?;
    let keys = keys(env.var(FROM)?);
    let sending = Sending {
        keys: &keys,
        max_bytes: mail::TWO_PART_BYTES,
        recipients,
        paragraphs,
    };
    mail::announced(env, stamp, &sending, &[Given::secret(&key)])?;
    Ok(key)
}

fn read_back(env: &Env) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let recipients = Recipients::of(env, false)?;
    let key = sent(env, &stamp, &recipients, 1)?;
    let api = Api::new(API)?.bearer(key.expose())?;
    let word = stamp.word();
    let listed = eventually(SETTLE, "the email in Resend's list", || {
        let listed = api.get("/emails", &[("limit", "100")])?.ok()?.json()?;
        Ok(listed
            .pointer("/data")
            .and_then(Value::as_array)
            .and_then(|emails| {
                emails.iter().find(|email| {
                    email
                        .pointer("/subject")
                        .and_then(Value::as_str)
                        .is_some_and(|subject| subject.contains(&word))
                })
            })
            .cloned())
    })?;
    let id = listed
        .pointer("/id")
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::new("Resend listed the email with no id"))?;
    let email = api.get(&format!("/emails/{id}"), &[])?.ok()?.json()?;
    ensure(
        email
            .pointer("/message_id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty()),
        || format!("Resend gave the email {id} no message_id at once: {email}"),
    )?;
    for (field, address) in [("to", &recipients.to), ("cc", &recipients.cc)] {
        let listed = email.get(field).unwrap_or(&Value::Null);
        ensure(names(listed, address), || {
            format!("Resend lists the email's {field} as {listed}, not {address}")
        })?;
    }
    eventually(SETTLE, "Resend's delivered event", || {
        let email = api.get(&format!("/emails/{id}"), &[])?.ok()?.json()?;
        match email.pointer("/last_event").and_then(Value::as_str) {
            Some("delivered") => Ok(Some(())),
            Some(failed @ ("bounced" | "failed" | "suppressed" | "complained")) => {
                Err(Failure::new(format!("Resend says the email {id} {failed}")))
            }
            _ => Ok(None),
        }
    })
}

/// Whether the addresses `listed` name `address`.
fn names(listed: &Value, address: &str) -> bool {
    listed
        .as_array()
        .is_some_and(|listed| listed.iter().any(|named| named.as_str() == Some(address)))
}

fn two_parts(env: &Env) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let recipients = Recipients::of(env, false)?;
    sent(env, &stamp, &recipients, mail::TWO_PART_PARAGRAPHS)?;
    mail::received(env, &stamp, &recipients, 2).map(|_| ())
}

fn blind_copy(env: &Env) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let recipients = Recipients::of(env, true)?;
    sent(env, &stamp, &recipients, 1)?;
    mail::received(env, &stamp, &recipients, 1).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_named_in_a_list() {
        let listed = serde_json::json!(["a@example.org", "b@example.org"]);
        assert!(names(&listed, "b@example.org"));
        assert!(!names(&listed, "c@example.org"));
        assert!(!names(&Value::Null, "a@example.org"));
    }
}
