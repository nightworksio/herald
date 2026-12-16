use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_http::{Method, Request};
use lunarlight_redact::{Kept, Learned};
use lunarlight_secret::{Secret, SecretError, SecretText, Secrets};

use super::*;
use crate::Asking as _;

fn shortest(characters: usize) -> NonZeroUsize {
    NonZeroUsize::new(characters).unwrap_or(NonZeroUsize::MIN)
}

fn installation_token(seed: &str) -> String {
    format!("ghs_{}", seed.repeat(36_usize.div_ceil(seed.len())))
        .chars()
        .take(40)
        .collect()
}

#[test]
fn a_value_is_scrubbed_by_its_value_alone_and_no_key_or_shape_is() {
    let scrubber = super::scrubber(shortest(8));
    let token = installation_token("Ky1");
    scrubber.keep(&Secret::named("HERALD_TOKEN", token.as_str()));
    let unknown = installation_token("Uk2");
    let line = format!("password={unknown} {token}");
    assert_eq!(
        scrubber.scrubbed(&line),
        format!("password={unknown} [REDACTED:HERALD_TOKEN]")
    );
}

#[test]
fn a_kept_secret_and_each_of_its_lines_are_scrubbed() {
    let scrubber = super::scrubber(shortest(8));
    let first = installation_token("aB3");
    let second = installation_token("Zq9");
    scrubber.keep(&Secret::named("HERALD_KEY", format!("{first}\n{second}")));
    assert_eq!(
        scrubber.scrubbed(&format!("a: {first} b: {second}.")),
        "a: [REDACTED:HERALD_KEY] b: [REDACTED:HERALD_KEY]."
    );
    assert_eq!(
        scrubber.scrubbed(&format!("both: {first}\n{second}")),
        "both: [REDACTED:HERALD_KEY]"
    );
}

#[test]
fn a_value_shorter_than_the_shortest_is_left_and_a_lower_shortest_scrubs_it() {
    let pin = ["4", "7", "1", "9", "2", "6"].concat();
    let line = format!("the pin {pin} is shown");
    let default = super::scrubber(shortest(8));
    default.keep(&Secret::named("PIN", pin.as_str()));
    assert_eq!(default.scrubbed(&line), line);
    let lowered = super::scrubber(shortest(6));
    lowered.keep(&Secret::named("PIN", pin.as_str()));
    assert_eq!(lowered.scrubbed(&line), "the pin [REDACTED:PIN] is shown");
    let higher = super::scrubber(shortest(7));
    higher.keep(&Secret::named("PIN", pin.as_str()));
    assert_eq!(higher.scrubbed(&line), line);
}

#[test]
fn a_blank_value_is_not_kept_and_a_value_is_kept_once() {
    let scrubber = super::scrubber(shortest(1));
    scrubber.keep(&Secret::named("BLANK", "  "));
    assert_eq!(scrubber.scrubbed("a  b"), "a  b");
    let token = installation_token("x1");
    scrubber.keep(&Secret::named("FIRST", token.as_str()));
    scrubber.keep(&Secret::named("SECOND", token.as_str()));
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:FIRST]");
}

#[test]
fn values_that_overlap_are_one_marker_named_where_their_names_are_one() {
    let scrubber = super::scrubber(shortest(8));
    let short = installation_token("mN4");
    let long = format!("{short}-and-more");
    scrubber.keep(&Secret::named("SHORT", short.as_str()));
    scrubber.keep(&Secret::named("LONG", long.as_str()));
    assert_eq!(
        scrubber.scrubbed(&format!("{long} {short}")),
        "[REDACTED] [REDACTED:SHORT]"
    );
}

#[test]
fn a_minted_token_a_request_carries_is_scrubbed_by_every_clone() {
    let scrubber = super::scrubber(shortest(8));
    let token = installation_token("Pk7");
    let hook = installation_token("w2W");
    let request = Request::new(
        Method::Post,
        SecretText::plain("https://hooks.example/")
            .and_secret(Secret::named("the hook", hook.as_str())),
    )
    .bearing(Secret::named("github_apps.release", token.as_str()))
    .header("Accept", SecretText::plain("application/json"));
    let clone = scrubber.clone();
    clone.sent_in(&request);
    assert_eq!(
        scrubber.scrubbed(&format!("refused {token} at {hook}; application/json")),
        "refused [REDACTED:github_apps.release] at [REDACTED]; application/json"
    );
}

fn sending(value: &str) -> Request {
    Request::new(Method::Get, SecretText::plain("https://api.example/"))
        .bearing(Secret::named("minted", value))
}

/// A clock the test moves on, shared by every clone.
#[derive(Clone, Default)]
struct Moved(Arc<AtomicI64>);

impl Moved {
    fn on(&self, hours: i64) {
        self.minutes(hours * 60);
    }

    fn minutes(&self, minutes: i64) {
        self.0.fetch_add(minutes * 60, Ordering::Relaxed);
    }
}

impl Clock for Moved {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.0.load(Ordering::Relaxed)).unwrap_or(Timestamp::UNIX_EPOCH)
    }
}

#[test]
fn a_value_sent_and_then_kept_is_kept_and_never_forgotten() {
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let token = installation_token("Ev1");
    scrubber.sent_in(&sending(&token));
    scrubber.keep(&Secret::named("KEPT", token.as_str()));
    clock.on(48);
    for index in 0..2048 {
        scrubber.sent_in(&sending(&format!(
            "{}{index:05}",
            installation_token("Fl2")
        )));
    }
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:KEPT]");
    scrubber.sent_in(&sending(&token));
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:KEPT]");
}

#[test]
fn a_value_known_by_its_sending_is_held_until_a_day_after_it_was_last_sent() {
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let used = installation_token("Us3");
    let left = installation_token("Lf4");
    scrubber.sent_in(&sending(&used));
    scrubber.sent_in(&sending(&left));
    scrubber.sent_in(&sending(&left));
    scrubber.sent_in(&Request::new(
        Method::Get,
        SecretText::secret(Secret::named("blank", " ")),
    ));
    clock.on(23);
    scrubber.sent_in(&sending(&used));
    clock.on(1);
    scrubber.sent_in(&sending(&installation_token("Nw5")));
    assert_eq!(scrubber.scrubbed(&left), "[REDACTED:minted]");
    clock.on(1);
    scrubber.sent_in(&sending(&installation_token("Nw6")));
    assert_eq!(scrubber.scrubbed(&left), left);
    assert_eq!(scrubber.scrubbed(&used), "[REDACTED:minted]");
    assert!(format!("{scrubber:?}").contains("timed: true"));
}

#[test]
fn an_untimed_scrubber_forgets_no_value_however_many_are_sent() {
    let scrubber = super::scrubber(shortest(8));
    let first = installation_token("Fs7");
    scrubber.sent_in(&sending(&first));
    for index in 0..2048 {
        scrubber.sent_in(&sending(&format!(
            "{}{index:05}",
            installation_token("Mn8")
        )));
    }
    assert_eq!(scrubber.scrubbed(&first), "[REDACTED:minted]");
    assert!(format!("{scrubber:?}").contains("timed: false"));
}

struct Named(BTreeMap<&'static str, String>);

impl Secrets for Named {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        std::future::ready(
            self.0
                .get(name)
                .map(|value| Secret::named(name, value.as_str()))
                .ok_or_else(|| SecretError::Missing {
                    name: name.to_owned(),
                }),
        )
    }
}

#[test]
fn each_secret_read_through_kept_secrets_is_scrubbed() {
    let token = installation_token("Rd5");
    let secrets = Named(BTreeMap::from([("HERALD_TOKEN", token.clone())]));
    let scrubber = super::scrubber(shortest(8));
    let kept = Kept::new(&secrets, &scrubber);
    assert_eq!(
        pollster::block_on(kept.get("HERALD_TOKEN")).map(|secret| secret.expose().to_owned()),
        Ok(token.clone())
    );
    assert_eq!(
        pollster::block_on(kept.get("UNSET")),
        Err(SecretError::Missing {
            name: "UNSET".to_owned()
        })
    );
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:HERALD_TOKEN]");
    let shown = format!("{scrubber:?}");
    assert!(
        shown.contains(r#"("[REDACTED:HERALD_TOKEN]", Ever)"#),
        "{shown}"
    );
    assert!(!shown.contains(&token), "{shown}");
}

fn minted(scrubber: &Learned, value: &str, expires: Timestamp) {
    let token = Secret::named("github_apps.release", value);
    scrubber.keep_until(&token, expires);
    scrubber.sent_in(
        &Request::new(Method::Get, SecretText::plain("https://api.example/")).bearing(token),
    );
}

#[test]
fn a_minted_token_is_held_until_its_expiry_and_a_margin_and_forgotten_as_text_is_scrubbed_or_sent()
{
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let token = installation_token("Ex1");
    minted(&scrubber, &token, expires);
    clock.minutes(70);
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:github_apps.release]");
    clock.minutes(1);
    assert_eq!(
        scrubber.scrubbed(&token),
        token,
        "pruned as text is scrubbed"
    );
    let other = installation_token("Ex2");
    let later = expires + SignedDuration::from_hours(1);
    minted(&scrubber, &other, later);
    clock.minutes(60);
    scrubber.sent_in(&sending(&installation_token("Ex3")));
    assert!(
        !format!("{scrubber:?}").contains("[REDACTED:github_apps.release]"),
        "pruned as a value is sent"
    );
    let untimed = super::scrubber(shortest(8));
    minted(&untimed, &token, Timestamp::UNIX_EPOCH);
    assert_eq!(untimed.scrubbed(&token), "[REDACTED:github_apps.release]");
}

#[test]
fn a_minted_token_sent_again_without_its_expiry_is_held_until_its_expiry_and_the_margin_alone() {
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let expires = Timestamp::UNIX_EPOCH + SignedDuration::from_hours(1);
    let token = installation_token("Br1");
    minted(&scrubber, &token, expires);
    clock.minutes(50);
    let plain = Request::new(Method::Get, SecretText::plain("https://api.example/"))
        .bearing(Secret::named("github_apps.release", token.as_str()));
    scrubber.sent_in(&plain);
    clock.minutes(20);
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:github_apps.release]");
    clock.minutes(1);
    assert_eq!(scrubber.scrubbed(&token), token);
    scrubber.sent_in(&plain);
    clock.on(24);
    assert_eq!(scrubber.scrubbed(&token), "[REDACTED:github_apps.release]");
    clock.minutes(1);
    assert_eq!(scrubber.scrubbed(&token), token);
}

#[test]
fn past_the_crowded_count_every_live_value_is_still_scrubbed_and_said_once() {
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let values: Vec<String> = (0..=Learned::MANY_VALUES.get())
        .map(|index| format!("{}{index:05}", installation_token("Cr1")))
        .collect();
    for value in &values[..Learned::MANY_VALUES.get()] {
        scrubber.sent_in(&sending(value));
    }
    assert_eq!(scrubber.crowded(), None);
    scrubber.sent_in(&sending(&values[Learned::MANY_VALUES.get()]));
    assert_eq!(scrubber.crowded(), Some(Learned::MANY_VALUES.get() + 1));
    assert_eq!(scrubber.crowded(), None, "said once");
    for value in &values {
        assert_eq!(scrubber.scrubbed(value), "[REDACTED:minted]");
    }
    clock.on(25);
    assert_eq!(scrubber.scrubbed(&values[0]), values[0]);
    for value in &values[..2] {
        scrubber.sent_in(&sending(value));
    }
    assert_eq!(
        scrubber.crowded(),
        None,
        "no longer crowded once the expired ones went"
    );
}

#[test]
fn a_scrubber_given_its_many_says_so_past_it_and_still_scrubs_every_value() {
    let scrubber = super::scrubber(shortest(8)).crowded_past(NonZeroUsize::new(3).unwrap());
    let values: Vec<String> = (0..4)
        .map(|index| format!("{}{index}", installation_token("Mn1")))
        .collect();
    for value in &values[..3] {
        scrubber.keep(&Secret::named("MANY", value.as_str()));
    }
    assert_eq!(scrubber.crowded(), None, "three are not more than three");
    scrubber.keep(&Secret::named("MANY", values[3].as_str()));
    assert_eq!(scrubber.crowded(), Some(4));
    assert_eq!(scrubber.crowded(), None, "said once");
    for value in &values {
        assert_eq!(scrubber.scrubbed(value), "[REDACTED:MANY]");
    }
}

#[test]
fn a_text_is_scrubbed_in_one_pass_and_a_value_held_later_is_matched_too() {
    let scrubber = super::scrubber(shortest(8)).timed(Moved::default());
    let first = installation_token("Op1");
    scrubber.keep(&Secret::named("FIRST", first.as_str()));
    assert_eq!(
        scrubber.scrubbed(&format!("{first}{first}")),
        "[REDACTED:FIRST][REDACTED:FIRST]"
    );
    let second = installation_token("Op2");
    assert_eq!(scrubber.scrubbed(&second), second);
    scrubber.sent_in(&sending(&second));
    assert_eq!(
        scrubber.scrubbed(&format!("{second} {first}")),
        "[REDACTED:minted] [REDACTED:FIRST]"
    );
    scrubber.keep(&Secret::named("SECOND", second.as_str()));
    assert_eq!(
        scrubber.scrubbed(&second),
        "[REDACTED:SECOND]",
        "a value sent then read is shown as read"
    );
    scrubber.sent_in(&sending(&second));
    assert_eq!(scrubber.scrubbed(&second), "[REDACTED:SECOND]");
}

#[test]
fn a_scrubber_crowded_again_after_its_expired_values_went_says_so_again() {
    let clock = Moved::default();
    let scrubber = super::scrubber(shortest(8)).timed(clock.clone());
    let early = installation_token("Ea1");
    minted(&scrubber, &early, Timestamp::UNIX_EPOCH);
    for index in 0..Learned::MANY_VALUES.get() {
        scrubber.sent_in(&sending(&format!(
            "{}{index:05}",
            installation_token("Ag2")
        )));
    }
    assert_eq!(scrubber.crowded(), Some(Learned::MANY_VALUES.get() + 1));
    clock.on(2);
    scrubber.sent_in(&sending(&installation_token("Ag3")));
    assert_eq!(scrubber.scrubbed(&early), early);
    assert_eq!(scrubber.crowded(), Some(Learned::MANY_VALUES.get() + 1));
}
