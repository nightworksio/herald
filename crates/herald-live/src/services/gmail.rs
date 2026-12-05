//! Gmail: announcements sent through the Gmail API, as a Workspace user by
//! a service account and by a refresh token, and with each way of handling
//! blind copies, each read from the mailboxes they went to.

use crate::check::{Check, Failure};
use crate::env::Env;
use crate::events::Stamp;
use crate::herald::Given;
use crate::mail::{self, BCC, CC, DEFAULT_BYTES, Recipients, Sending, TO};

/// The Workspace service account that sends by domain-wide delegation
/// with `gmail.send`, by its address.
pub(crate) const ACCOUNT: &str = "HERALD_LIVE_GMAIL_ACCOUNT";
/// Its private key, the PEM its key file's `private_key` holds.
pub(crate) const KEY: &str = "HERALD_LIVE_GMAIL_KEY";
/// The Workspace user each message is sent as.
pub(crate) const FROM: &str = "HERALD_LIVE_GMAIL_FROM";
/// The OAuth client a refresh token was granted to, by its id.
pub(crate) const CLIENT_ID: &str = "HERALD_LIVE_GMAIL_CLIENT_ID";
/// That client's secret.
pub(crate) const CLIENT_SECRET: &str = "HERALD_LIVE_GMAIL_CLIENT_SECRET";
/// A refresh token [`FROM`] granted the client with `gmail.send`.
pub(crate) const REFRESH_TOKEN: &str = "HERALD_LIVE_GMAIL_REFRESH_TOKEN";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "gmail::a_service_account_sends_as_its_user",
        needs: &[ACCOUNT, KEY, FROM, TO, CC, mail::ACCOUNT, mail::KEY],
        run: by_service_account,
    },
    Check {
        name: "gmail::a_refresh_token_sends",
        needs: &[
            CLIENT_ID,
            CLIENT_SECRET,
            REFRESH_TOKEN,
            FROM,
            TO,
            CC,
            mail::ACCOUNT,
            mail::KEY,
        ],
        run: by_refresh_token,
    },
    Check {
        name: "gmail::separate_blind_copies_are_delivered",
        needs: &[ACCOUNT, KEY, FROM, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: separately,
    },
    Check {
        name: "gmail::header_blind_copies_are_delivered_unshown",
        needs: &[ACCOUNT, KEY, FROM, TO, CC, BCC, mail::ACCOUNT, mail::KEY],
        run: by_header,
    },
];

/// How a check signs in to Gmail.
enum Signing {
    ServiceAccount,
    RefreshToken,
}

fn sent(env: &Env, signing: &Signing, blind: Option<&str>) -> Result<(), Failure> {
    let stamp = Stamp::new();
    let recipients = Recipients::of(env, blind.is_some())?;
    let from = env.var(FROM)?;
    let blind_copies = blind
        .map(|how| format!("blind_copies = \"{how}\"\n"))
        .unwrap_or_default();
    let (signed_in, secrets) = match signing {
        Signing::ServiceAccount => (
            format!(
                "service_account = \"{}\"\nprivate_key = {{ secret = \"{KEY}\" }}\n",
                env.var(ACCOUNT)?
            ),
            vec![env.secret(KEY)?],
        ),
        Signing::RefreshToken => (
            format!(
                "client_id = \"{}\"\nclient_secret = {{ secret = \"{CLIENT_SECRET}\" }}\nrefresh_token = {{ secret = \"{REFRESH_TOKEN}\" }}\n",
                env.var(CLIENT_ID)?
            ),
            vec![env.secret(CLIENT_SECRET)?, env.secret(REFRESH_TOKEN)?],
        ),
    };
    let keys = format!(
        "transport = \"gmail\"\nfrom = \"herald live <{from}>\"\n{signed_in}{blind_copies}"
    );
    let given: Vec<Given<'_>> = secrets.iter().map(Given::secret).collect();
    let sending = Sending {
        keys: &keys,
        max_bytes: DEFAULT_BYTES,
        recipients: &recipients,
        paragraphs: 1,
    };
    mail::announced(env, &stamp, &sending, &given)?;
    mail::received(env, &stamp, &recipients, 1).map(|_| ())
}

fn by_service_account(env: &Env) -> Result<(), Failure> {
    sent(env, &Signing::ServiceAccount, None)
}

fn by_refresh_token(env: &Env) -> Result<(), Failure> {
    sent(env, &Signing::RefreshToken, None)
}

fn separately(env: &Env) -> Result<(), Failure> {
    sent(env, &Signing::ServiceAccount, Some("separate"))
}

fn by_header(env: &Env) -> Result<(), Failure> {
    sent(env, &Signing::ServiceAccount, Some("header"))
}
