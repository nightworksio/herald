//! How herald sends again, within a run, a request it may repeat whose
//! answer was a failure that may pass (ADR-0125).

use jiff::SignedDuration;
#[cfg(test)]
use lunarlight_backoff::Backoff;
use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_pace::Heard;

use crate::http::{HttpError, Response};

/// How a request herald may repeat is sent again where it failed in a way
/// that may pass: a server's own failure but 501, no answer in time, no
/// connection, or a 403 or 429 whose `Retry-After` says when to ask again
/// (ADR-0125).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    /// How many more times such a request is sent after its first.
    pub times: u32,
    /// The wait before it is sent the second time, doubled before each
    /// time after.
    pub wait: SignedDuration,
    /// The longest wait an answer's `Retry-After` may ask for and still be
    /// waited out; an answer asking longer is not sent again.
    pub after: SignedDuration,
}

impl Retry {
    /// How many more times a request is sent where the config says
    /// nothing.
    pub const TIMES: u32 = 2;
    /// The most more times a config may send a request: four times the
    /// default.
    pub const TIMES_MOST: u32 = Self::TIMES * 4;
    /// The first wait where the config says nothing.
    pub const WAIT: SignedDuration = SignedDuration::from_secs(1);
    /// The longest first wait a config may set: four times the default.
    pub const WAIT_MOST: SignedDuration = SignedDuration::from_secs(4);
    /// The longest `Retry-After` waited out where the config says nothing.
    pub const AFTER: SignedDuration = SignedDuration::from_mins(1);
    /// The longest `Retry-After` a config may let herald wait out: four
    /// times the default.
    pub const AFTER_MOST: SignedDuration = SignedDuration::from_mins(4);
    /// The settings where the config says nothing.
    pub const STANDARD: Self = Self {
        times: Self::TIMES,
        wait: Self::WAIT,
        after: Self::AFTER,
    };
    /// No request sent again.
    pub const NEVER: Self = Self {
        times: 0,
        ..Self::STANDARD
    };

    /// How long to wait before sending a request again whose sending
    /// numbered `sent`, the first being 0, came to `answer`; none where it
    /// is not sent again: it succeeded, failed in a way that does not pass,
    /// was sent as many times as these settings allow, its `Retry-After`
    /// asks for longer than `after`, or it is a rate limit that says no
    /// `Retry-After`, which herald does not ask again within the run. It is
    /// Lunarlight's decision, a time-out sent again and a `Retry-After`
    /// alone read for a wait, and an answer larger than its request reads
    /// is not sent again.
    #[must_use]
    pub fn wait(&self, sent: u32, answer: &Result<Response, HttpError>) -> Option<SignedDuration> {
        let headers;
        let heard = match answer {
            Ok(response) => {
                headers = Headers::received(
                    response
                        .headers
                        .iter()
                        .map(|(name, value)| (name.as_str(), value.as_str())),
                );
                Heard::Answered {
                    status: response.status,
                    headers: &headers,
                    body: None,
                }
            }
            Err(HttpError::TimedOut) => Heard::Unanswered(UnansweredKind::TimedOut),
            Err(HttpError::Unconnected { .. }) => Heard::Unanswered(UnansweredKind::Unconnected),
            Err(HttpError::Unreachable { .. }) => Heard::Unanswered(UnansweredKind::Broken),
            Err(HttpError::Unsendable { .. }) => Heard::Unanswered(UnansweredKind::Unsendable),
            Err(HttpError::Refused { .. } | HttpError::Larger { .. }) => return None,
        };
        let wait = self.lunarlight().again_heard(sent, heard, &[])?;
        SignedDuration::try_from(wait).ok()
    }

    /// The same settings as Lunarlight's: a request sent `times` more
    /// after its first, a time-out sent again, and a `Retry-After` alone
    /// naming a wait.
    const fn lunarlight(&self) -> lunarlight_pace::Retry {
        lunarlight_pace::Retry {
            attempts: self.times.saturating_add(1),
            wait: self.wait.unsigned_abs(),
            longest: self.after.unsigned_abs(),
            timed_out: true,
            reset: false,
        }
    }

    /// The wait before the sending after the one numbered `sent`: `wait`,
    /// doubled `sent` times, and never longer than `after`.
    #[cfg(test)]
    fn backed_off(&self, sent: u32) -> SignedDuration {
        let backoff = Backoff {
            first: self.wait.min(self.after).unsigned_abs(),
            longest: self.after.unsigned_abs(),
            jitter: false,
        };
        SignedDuration::try_from(backoff.wait(sent, None)).unwrap_or(self.after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(status: u16, headers: &[(&str, &str)]) -> Response {
        Response {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
            body: Vec::new(),
        }
    }

    #[test]
    fn a_failure_that_may_pass_is_waited_on_doubling_each_time() {
        let retry = Retry {
            times: 3,
            ..Retry::STANDARD
        };
        for answer in [
            Ok(answered(502, &[])),
            Err(HttpError::TimedOut),
            Err(HttpError::Unconnected {
                reason: "refused".to_owned(),
            }),
            Err(HttpError::unreachable("reset")),
        ] {
            assert_eq!(retry.wait(0, &answer), Some(SignedDuration::from_secs(1)));
            assert_eq!(retry.wait(1, &answer), Some(SignedDuration::from_secs(2)));
            assert_eq!(retry.wait(2, &answer), Some(SignedDuration::from_secs(4)));
            assert_eq!(retry.wait(3, &answer), None);
        }
    }

    #[test]
    fn a_request_no_client_sends_as_it_is_written_is_not_sent_again() {
        let unsendable = Err(HttpError::Unsendable {
            reason: "a header value ends in a space".to_owned(),
        });
        assert_eq!(Retry::STANDARD.wait(0, &unsendable), None);
    }

    #[test]
    fn a_success_or_a_lasting_failure_is_not_sent_again() {
        for answer in [
            Ok(answered(200, &[])),
            Ok(answered(304, &[])),
            Ok(answered(403, &[])),
            Ok(answered(429, &[("x-ratelimit-remaining", "0")])),
            Ok(answered(404, &[("Retry-After", "1")])),
            Ok(answered(501, &[])),
            Err(HttpError::Refused {
                url: "https://elsewhere.example".to_owned(),
            }),
            Err(HttpError::Larger {
                most: 1,
                status: 503,
            }),
        ] {
            assert_eq!(Retry::STANDARD.wait(0, &answer), None, "{answer:?}");
        }
        assert_eq!(Retry::NEVER.wait(0, &Ok(answered(503, &[]))), None);
    }

    #[test]
    fn a_retry_after_is_waited_out_up_to_its_longest() {
        for limited in [403, 429] {
            assert_eq!(
                Retry::STANDARD.wait(0, &Ok(answered(limited, &[("Retry-After", "30")]))),
                Some(SignedDuration::from_secs(30))
            );
        }
        let asked = |after| Ok(answered(503, &[("Retry-After", after)]));
        assert_eq!(
            Retry::STANDARD.wait(0, &asked("7")),
            Some(SignedDuration::from_secs(7))
        );
        assert_eq!(
            Retry::STANDARD.wait(1, &asked("60")),
            Some(SignedDuration::from_mins(1))
        );
        assert_eq!(Retry::STANDARD.wait(0, &asked("61")), None);
    }

    #[test]
    fn a_doubled_wait_is_never_longer_than_the_longest_retry_after() {
        let retry = Retry {
            times: Retry::TIMES_MOST,
            wait: Retry::WAIT_MOST,
            after: SignedDuration::from_secs(10),
        };
        let failed = Ok(answered(500, &[]));
        assert_eq!(retry.wait(1, &failed), Some(SignedDuration::from_secs(8)));
        assert_eq!(retry.wait(2, &failed), Some(SignedDuration::from_secs(10)));
        assert_eq!(retry.wait(7, &failed), Some(SignedDuration::from_secs(10)));
        assert_eq!(retry.backed_off(u32::MAX), SignedDuration::from_secs(10));
    }
}
