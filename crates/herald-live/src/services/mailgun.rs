//! Mailgun, in each of its regions: doctor's test message and a two-part
//! announcement with a blind copy, sent over TLS alone, read back from the
//! mailboxes.

use crate::check::{Check, Failure};
use crate::env::Env;
use crate::herald::Given;
use crate::mail::{self, BCC, CC, TO};

/// A sending key of the US region's domain, or the account's API key.
pub(crate) const US_KEY: &str = "HERALD_LIVE_MAILGUN_US_API_KEY";
/// The US region's sending domain, such as `mg.example.org`.
pub(crate) const US_DOMAIN: &str = "HERALD_LIVE_MAILGUN_US_DOMAIN";
/// A sending key of the EU region's domain, or the account's API key.
pub(crate) const EU_KEY: &str = "HERALD_LIVE_MAILGUN_EU_API_KEY";
/// The EU region's sending domain.
pub(crate) const EU_DOMAIN: &str = "HERALD_LIVE_MAILGUN_EU_DOMAIN";
/// A sending key of the AU region's domain, or the account's API key.
pub(crate) const AU_KEY: &str = "HERALD_LIVE_MAILGUN_AU_API_KEY";
/// The AU region's sending domain.
pub(crate) const AU_DOMAIN: &str = "HERALD_LIVE_MAILGUN_AU_DOMAIN";

/// One region's name, as herald.toml writes it, and its variables.
struct Region {
    name: &'static str,
    key: &'static str,
    domain: &'static str,
}

const US: Region = Region {
    name: "us",
    key: US_KEY,
    domain: US_DOMAIN,
};
const EU: Region = Region {
    name: "eu",
    key: EU_KEY,
    domain: EU_DOMAIN,
};
const AU: Region = Region {
    name: "au",
    key: AU_KEY,
    domain: AU_DOMAIN,
};

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "mailgun::us_doctor_posts_a_test_message",
        needs: &[US_KEY, US_DOMAIN, TO, CC, mail::ACCOUNT, mail::KEY],
        run: |env| doctored(env, &US),
    },
    Check {
        name: "mailgun::us_a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[US_KEY, US_DOMAIN, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: |env| two_parts(env, &US),
    },
    Check {
        name: "mailgun::eu_doctor_posts_a_test_message",
        needs: &[EU_KEY, EU_DOMAIN, TO, CC, mail::ACCOUNT, mail::KEY],
        run: |env| doctored(env, &EU),
    },
    Check {
        name: "mailgun::eu_a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[EU_KEY, EU_DOMAIN, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: |env| two_parts(env, &EU),
    },
    Check {
        name: "mailgun::au_doctor_posts_a_test_message",
        needs: &[AU_KEY, AU_DOMAIN, TO, CC, mail::ACCOUNT, mail::KEY],
        run: |env| doctored(env, &AU),
    },
    Check {
        name: "mailgun::au_a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[AU_KEY, AU_DOMAIN, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: |env| two_parts(env, &AU),
    },
];

/// The destination's keys for `region`: its domain, sending as `live@` it,
/// each message over TLS alone.
fn keys(env: &Env, region: &Region) -> Result<String, Failure> {
    let domain = env.var(region.domain)?;
    Ok(format!(
        "transport = \"mailgun\"\nregion = \"{}\"\ndomain = \"{domain}\"\nfrom = \"herald live <live@{domain}>\"\napi_key = {{ secret = \"{}\" }}\nrequire_tls = true\n",
        region.name, region.key
    ))
}

fn sent(
    env: &Env,
    region: &Region,
    send: fn(&Env, &str, &[Given<'_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let key = env.secret(region.key)?;
    send(env, &keys(env, region)?, &[Given::secret(&key)])
}

fn doctored(env: &Env, region: &Region) -> Result<(), Failure> {
    sent(env, region, mail::doctored)
}

fn two_parts(env: &Env, region: &Region) -> Result<(), Failure> {
    sent(env, region, mail::two_parts_with_a_blind_copy)
}
