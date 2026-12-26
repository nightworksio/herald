use herald_core::{Declined, Facts, Sent, Step, Waits, already_deleted, status};
use herald_ports::signed;
use jiff::SignedDuration;
use lunarlight_chat::{Error, Kind, Posted, Vendor};

use crate::reading::Untaken;

/// The most characters of what a vendor said that a refusal repeats.
const QUOTED: usize = 200;

/// The message `id` the ledger records of `vendor`, to be edited, deleted
/// or replied to; declined as `what` where it names nothing in a URL's
/// path.
///
/// # Errors
///
/// Where `id` is empty, `.` or `..`, or not written as `vendor` writes an
/// id.
pub fn kept(vendor: Vendor, id: &str, what: &'static str) -> Result<Posted, Untaken> {
    Declined::segment(id, what)?;
    Ok(Posted::kept(vendor, id)?)
}

/// What `answer`, read by the target that asked, says as herald records it:
/// landed, with the message it made, where the vendor took it; a wait, the
/// one it named or the one `waits` gives, where it asks for one; its
/// refusal otherwise.
#[must_use]
pub fn sent(answer: Result<Posted, Error>, waits: Waits) -> Sent {
    match answer {
        Ok(posted) => Sent::Landed(Facts {
            message: posted.id().map(ToOwned::to_owned),
            thread: posted.thread().map(ToOwned::to_owned),
            permalink: posted.permalink().map(ToOwned::to_owned),
        }),
        Err(error) => {
            wait(&error, waits).map_or_else(|| Sent::Refused(refusal(&error)), Sent::RetryAfter)
        }
    }
}

/// What the answer to `step`, which leaves no message, says as herald
/// records it: landed with no message where the vendor took it, or where it
/// deletes a message already gone, and as [`sent`] says it otherwise.
#[must_use]
pub fn acted(step: &Step, answer: Result<(), Error>, waits: Waits) -> Sent {
    match answer {
        Err(error)
            if !error
                .status()
                .is_some_and(|answered| already_deleted(step, answered)) =>
        {
            sent(Err(error), waits)
        }
        _ => Sent::Landed(Facts::default()),
    }
}

/// How long `error` asks herald to wait: the wait the vendor named, or else
/// the one `waits` gives; none where it asks for no wait.
fn wait(error: &Error, waits: Waits) -> Option<SignedDuration> {
    let named = error.retry_after().and_then(signed);
    match error.reason() {
        Kind::RateLimited => Some(named.unwrap_or(waits.limited)),
        Kind::Down => Some(named.unwrap_or(waits.outage)),
        _ => error
            .status()
            .and_then(|answered| waits.after(answered, named)),
    }
}

/// `error` as herald says a refusal: the vendor refusing the request with
/// its status, where that is no success, and what it said, its code and its
/// sentence where it gives them and what it says the credential lacks, and
/// what may be done about the status; that its answer could not be read,
/// where it answered with a success and nothing herald reads; why the
/// request was not written, where no answer was read.
#[must_use]
pub fn refusal(error: &Error) -> String {
    refused(error, &said(error))
}

/// `error` as [`refusal`] says it, and after what the vendor said, what the
/// step it refused `lacked`, such as a permission.
#[must_use]
pub fn lacking(error: &Error, lacked: &str) -> String {
    refused(error, &format!("{}: {lacked}", said(error)))
}

/// `error` as herald says a refusal whose vendor `said` this.
fn refused(error: &Error, said: &str) -> String {
    match (error.vendor(), error.status()) {
        (Some(vendor), Some(answered)) if status::succeeded(answered) => {
            if said.is_empty() {
                format!("{vendor}'s answer could not be read")
            } else {
                format!("{vendor} refused it: {said}")
            }
        }
        (Some(vendor), Some(answered)) => {
            herald_ports::refusal(answered, &vendor.to_string(), said)
        }
        _ => error.to_string(),
    }
}

/// What the vendor said in refusing: a code that is a number and its
/// sentence as one phrase, a code that is a word and its sentence parted by
/// a colon; then what it says the credential lacks, where it names that.
fn said(error: &Error) -> String {
    let numbered = |code: &str| code.bytes().all(|byte| byte.is_ascii_digit());
    let said = match (error.code(), error.message()) {
        (Some(code), Some(message)) if numbered(code) => format!("{code} {message}"),
        (Some(code), Some(message)) => format!("{code}: {message}"),
        (Some(code), None) => code.to_owned(),
        (None, Some(message)) => message.to_string(),
        (None, None) => error.said().map(ToString::to_string).unwrap_or_default(),
    };
    let said: String = said.trim().chars().take(QUOTED).collect();
    match error.needed() {
        Some(needed) => format!("{said}, as the token lacks {needed}"),
        None => said,
    }
}

#[cfg(test)]
mod tests;
