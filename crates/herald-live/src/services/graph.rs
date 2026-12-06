//! Microsoft Graph: doctor's test message and a two-part announcement with
//! a blind copy, sent from a Microsoft 365 mailbox, read back from the
//! mailboxes.

use crate::check::{Check, Failure};
use crate::env::Env;
use crate::herald::Given;
use crate::mail::{self, BCC, CC, TO};

/// The Microsoft Entra tenant the app is registered in, by its id.
pub(crate) const TENANT: &str = "HERALD_LIVE_GRAPH_TENANT";
/// The app registration's client id.
pub(crate) const CLIENT_ID: &str = "HERALD_LIVE_GRAPH_CLIENT_ID";
/// The app registration's client secret. The app holds `Mail.Send` as an
/// application permission, limited to [`FROM`]'s mailbox by Exchange Online
/// RBAC for Applications.
pub(crate) const CLIENT_SECRET: &str = "HERALD_LIVE_GRAPH_CLIENT_SECRET";
/// The mailbox each message is sent from.
pub(crate) const FROM: &str = "HERALD_LIVE_GRAPH_FROM";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "graph::doctor_posts_a_test_message",
        needs: &[
            TENANT,
            CLIENT_ID,
            CLIENT_SECRET,
            FROM,
            TO,
            CC,
            mail::ACCOUNT,
            mail::KEY,
        ],
        run: doctored,
    },
    Check {
        name: "graph::a_two_part_announcement_threads_and_its_blind_copy_is_delivered",
        needs: &[
            TENANT,
            CLIENT_ID,
            CLIENT_SECRET,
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
        "transport = \"graph\"\ntenant = \"{}\"\nclient_id = \"{}\"\nclient_secret = {{ secret = \"{CLIENT_SECRET}\" }}\nfrom = \"herald live <{}>\"\n",
        env.var(TENANT)?,
        env.var(CLIENT_ID)?,
        env.var(FROM)?
    ))
}

fn sent(
    env: &Env,
    send: fn(&Env, &str, &[Given<'_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let secret = env.secret(CLIENT_SECRET)?;
    send(env, &keys(env)?, &[Given::secret(&secret)])
}

fn doctored(env: &Env) -> Result<(), Failure> {
    sent(env, mail::doctored)
}

fn two_parts(env: &Env) -> Result<(), Failure> {
    sent(env, mail::two_parts_with_a_blind_copy)
}
