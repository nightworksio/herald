//! Each answer of an email API that asks herald to wait, as Lunarlight's
//! mail reads it: the wait the provider asks for, else the one herald holds.

use herald_core::{Sent, Step, Waits};
use herald_testing::ScriptedHttp;
use jiff::SignedDuration;

use crate::{mailgun, ses};

const WAITS: Waits = Waits {
    outage: SignedDuration::from_secs(11),
    limited: SignedDuration::from_secs(13),
};

#[test]
fn amazon_ses_s_throttle_waits_as_it_asks_and_a_timed_out_request_waits_out_an_outage() {
    let email = ses::email().waiting(WAITS);
    for (answer, said) in [
        (
            ses::refused(
                400,
                &[
                    ("x-amzn-ErrorType", "ThrottlingException"),
                    ("Retry-After", "5"),
                ],
                "",
            ),
            Sent::RetryAfter(SignedDuration::from_secs(5)),
        ),
        (
            ses::refused(400, &ses::type_named("TooManyRequestsException"), ""),
            Sent::RetryAfter(SignedDuration::from_secs(13)),
        ),
        (
            ses::refused(408, &[], ""),
            Sent::RetryAfter(SignedDuration::from_secs(11)),
        ),
    ] {
        let http = ScriptedHttp::new(vec![answer]);
        assert_eq!(
            ses::sent(&email, &http, &Step::Post, &ses::announced()),
            said
        );
    }
}

#[test]
fn mailgun_s_sending_limit_waits_as_it_asks() {
    let http = ScriptedHttp::new(vec![mailgun::answer(420, &[("Retry-After", "5")], "")]);
    assert_eq!(
        mailgun::sent(&mailgun::email().waiting(WAITS), &http, &Step::Post),
        Sent::RetryAfter(SignedDuration::from_secs(5))
    );
}
