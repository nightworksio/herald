//! Amazon SES: doctor's test message and a two-part announcement with a
//! blind copy, sent through SES's API and read back from the mailboxes.

use crate::check::{Check, Failure};
use crate::env::Env;
use crate::herald::Given;
use crate::mail::{self, BCC, CC, TO};

/// The IAM access key's id, of a user or role allowed `ses:SendRawEmail`
/// and `ses:SendEmail` for the sending identity alone.
pub(crate) const ACCESS_KEY_ID: &str = "HERALD_LIVE_SES_ACCESS_KEY_ID";
/// Its secret access key.
pub(crate) const SECRET_ACCESS_KEY: &str = "HERALD_LIVE_SES_SECRET_ACCESS_KEY";
/// The AWS region the identity was verified in, such as `eu-west-1`.
pub(crate) const REGION: &str = "HERALD_LIVE_SES_REGION";
/// The address the checks send from, of an identity SES verified, out of
/// the sandbox or with the mailboxes verified.
pub(crate) const FROM: &str = "HERALD_LIVE_SES_FROM";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "ses::doctor_posts_a_test_message",
        needs: &[
            ACCESS_KEY_ID,
            SECRET_ACCESS_KEY,
            REGION,
            FROM,
            TO,
            CC,
            mail::ACCOUNT,
            mail::KEY,
        ],
        run: doctored,
    },
    Check {
        name: "ses::a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[
            ACCESS_KEY_ID,
            SECRET_ACCESS_KEY,
            REGION,
            FROM,
            TO,
            CC,
            BCC,
            mail::ACCOUNT,
            mail::KEY,
        ],
        run: two_parts,
    },
];

fn keys(env: &Env) -> Result<String, Failure> {
    Ok(format!(
        "transport = \"ses\"\nregion = \"{}\"\nfrom = \"herald live <{}>\"\naccess_key_id = {{ secret = \"{ACCESS_KEY_ID}\" }}\nsecret_access_key = {{ secret = \"{SECRET_ACCESS_KEY}\" }}\n",
        env.var(REGION)?,
        env.var(FROM)?
    ))
}

fn sent(
    env: &Env,
    send: fn(&Env, &str, &[Given<'_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let id = env.secret(ACCESS_KEY_ID)?;
    let key = env.secret(SECRET_ACCESS_KEY)?;
    send(env, &keys(env)?, &[Given::secret(&id), Given::secret(&key)])
}

fn doctored(env: &Env) -> Result<(), Failure> {
    sent(env, mail::doctored)
}

fn two_parts(env: &Env) -> Result<(), Failure> {
    sent(env, mail::two_parts_with_a_blind_copy)
}
