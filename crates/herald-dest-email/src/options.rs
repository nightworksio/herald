use std::fmt;

use herald_core::{SecretRef, Symbols, WaitOptions};
use schemars::JsonSchema;
use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::address::Mailbox;

/// How each message of an email destination leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "EmailTransport")]
pub enum Transport {
    /// Amazon SES, by `SendEmail` of its API version 2, each request signed
    /// with AWS Signature Version 4.
    Ses,
    /// Mailgun, by `messages.mime`, each request carrying its API key.
    Mailgun,
    /// Gmail, by `users.messages.send`, with a token from a refresh token or
    /// a Workspace service account.
    Gmail,
    /// Microsoft 365, by Microsoft Graph's `sendMail`, with an app's token
    /// from its client secret.
    Graph,
    /// Postmark, by `POST /email`, each request carrying a server token;
    /// Postmark writes each message from its parts, and threads none.
    Postmark,
    /// Resend, by `POST /emails`, each request carrying its API key; Resend
    /// writes each message from its parts.
    Resend,
}

/// What a transport that reads a message's recipients from its fields
/// alone does with a route's blind copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum BlindCopies {
    /// A route naming `bcc` is refused as the config loads.
    #[default]
    Refuse,
    /// The message goes to `to` and `cc`, and each `bcc` address is sent a
    /// message of its own, naming it alone in its `Bcc` field.
    Separate,
    /// The message names every `bcc` address in its `Bcc` field, and the
    /// provider is relied on to remove the field before delivering it. A
    /// provider that does not remove it shows every recipient the blind
    /// copies.
    Header,
}

/// The Microsoft cloud an app sending through Microsoft Graph is
/// registered in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "GraphCloud")]
pub enum GraphCloud {
    /// Microsoft's public cloud, Office 365 GCC among it.
    #[default]
    Public,
    /// Office 365 GCC High, on Azure Government.
    GccHigh,
    /// The Department of Defense's environment, on Azure Government.
    Dod,
    /// Microsoft's cloud in China, operated by 21Vianet.
    China,
}

/// An email destination, as `[destinations.*]` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DestinationOptions {
    /// How each message leaves: `ses`, Amazon SES's API, `mailgun`,
    /// Mailgun's, `gmail`, Gmail's, `graph`, Microsoft Graph's,
    /// `postmark`, Postmark's, or `resend`, Resend's.
    pub transport: Transport,
    /// Who each message is from, written `local@domain` or
    /// `Name <local@domain>`; its domain names each message's id.
    pub from: Mailbox,
    /// Where replies go, where not to `from`.
    pub reply_to: Option<Mailbox>,
    /// The most bytes a message holds, 262144 where unset: an announcement
    /// whose message would be longer is cut into more messages, or refused.
    pub max_bytes: Option<usize>,
    /// The region it sends from: on Amazon SES an AWS region, such as
    /// `eu-west-1` or `us-gov-west-1`; on Mailgun `us`, `eu` or `au`, the
    /// region its domain was made in.
    pub region: Option<String>,
    /// Whether Amazon SES is reached at its region's FIPS endpoint,
    /// `email-fips.<region>`, where AWS gives the region one; false where
    /// unset.
    pub fips: Option<bool>,
    /// Whether Amazon SES is reached at its region's endpoint on IPv4 and
    /// IPv6, under `api.aws`; false where unset.
    pub dual_stack: Option<bool>,
    /// The base URL its provider is reached at, an https URL of a host
    /// alone: on Amazon SES in place of its region's own endpoint, such as
    /// a VPC endpoint's; on Postmark in place of
    /// `https://api.postmarkapp.com`, on Resend in place of
    /// `https://api.resend.com`, such as a proxy's.
    pub endpoint: Option<String>,
    /// The secret holding the access key's id; `AWS_ACCESS_KEY_ID` where
    /// unset.
    pub access_key_id: Option<SecretRef>,
    /// The secret holding the secret access key; `AWS_SECRET_ACCESS_KEY`
    /// where unset.
    pub secret_access_key: Option<SecretRef>,
    /// The secret holding a session token, for temporary credentials such
    /// as a role's, `AWS_SESSION_TOKEN` among them; none is sent where
    /// unset.
    pub session_token: Option<SecretRef>,
    /// The Amazon SES configuration set each message is sent with, where it
    /// names one.
    pub configuration_set: Option<String>,
    /// The Mailgun domain each message is sent as, such as
    /// `mg.example.org`.
    pub domain: Option<String>,
    /// The secret holding the API key: on Mailgun a domain sending key or
    /// the account's, on Resend a key with sending access or full access.
    pub api_key: Option<SecretRef>,
    /// Whether Mailgun sends each message over TLS alone, not delivering
    /// it where the recipient's server offers none, by `o:require-tls`;
    /// false where unset, sending no such option.
    pub require_tls: Option<bool>,
    /// The secret holding the Postmark server token of the server each
    /// message is sent through.
    pub server_token: Option<SecretRef>,
    /// The Postmark message stream each message is sent through, by its
    /// id; the server's default transactional stream where unset.
    pub message_stream: Option<String>,
    /// The OAuth client's id: on Gmail the client a refresh token was
    /// granted to, on Microsoft Graph the app registration's.
    pub client_id: Option<String>,
    /// The secret holding the OAuth client's secret: on Gmail where the
    /// client has one, on Microsoft Graph the app registration's.
    pub client_secret: Option<SecretRef>,
    /// The secret holding a refresh token the sending Gmail user granted
    /// the client, with the `gmail.send` scope.
    pub refresh_token: Option<SecretRef>,
    /// The address of a Google Workspace service account that acts for
    /// the sending user by domain-wide delegation, in place of a refresh
    /// token.
    pub service_account: Option<String>,
    /// The secret holding the service account's private key, the PEM its
    /// key file's `private_key` holds.
    pub private_key: Option<SecretRef>,
    /// The mailbox each message is sent from: on Gmail the user a service
    /// account acts for, on Microsoft Graph the user whose mailbox sends;
    /// the address of `from` where unset.
    pub user: Option<String>,
    /// The Microsoft Entra tenant the app signs in under: its id or a
    /// domain of it.
    pub tenant: Option<String>,
    /// The Microsoft cloud the app is registered in: `public` where unset,
    /// `gcc-high`, `dod` or `china`.
    pub cloud: Option<GraphCloud>,
    /// The most bytes of a message herald sends through Microsoft Graph in
    /// one request: 3000000 where unset, at most 150000000, the largest
    /// message size Exchange Online lets an administrator set; `max_bytes`
    /// is bounded by it.
    pub request_bytes: Option<usize>,
    /// What Gmail and Microsoft Graph, which read a message's recipients
    /// from its fields alone, do with a route's `bcc`: `refuse` where
    /// unset, `separate`, or `header`, which relies on the provider to
    /// remove the field and shows every recipient the blind copies where
    /// it does not.
    pub blind_copies: Option<BlindCopies>,
    /// Whether an address may hold characters beyond ASCII before its `@`
    /// (SMTPUTF8, RFC 6531), on a transport whose provider documents that
    /// it sends to and from such addresses; false where unset.
    pub utf8_addresses: Option<bool>,
    /// The characters its messages write where its markup has none: a task
    /// done and to do, a rule and a text list's bullet.
    pub symbols: Option<Symbols>,
    /// How long it waits before sending again where its transport answers
    /// that it is unwell or limited and names no wait.
    pub waits: Option<WaitOptions>,
}

/// What a route says about email alone: whom each message goes to.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RouteOptions {
    /// The addresses written in each message's `To` field.
    #[serde(default, skip_serializing_if = "Addresses::is_empty")]
    pub to: Addresses,
    /// The addresses written in each message's `Cc` field.
    #[serde(default, skip_serializing_if = "Addresses::is_empty")]
    pub cc: Addresses,
    /// The addresses each message goes to unnamed in it.
    #[serde(default, skip_serializing_if = "Addresses::is_empty")]
    pub bcc: Addresses,
    /// Whether each recipient is sent a message of its own, naming it
    /// alone; one message goes to them all where unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separately: Option<bool>,
}

/// A list of mailboxes, written as a list or, for one, as its text alone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Addresses(pub Vec<Mailbox>);

impl Addresses {
    /// Whether it lists none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Addresses {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(Mailbox::written))
    }
}

struct Listed;

impl<'de> Visitor<'de> for Listed {
    type Value = Addresses;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an address or a list of addresses")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Addresses, E> {
        Mailbox::read(text).map(|mailbox| Addresses(vec![mailbox]))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Addresses, A::Error> {
        let mut listed = Vec::new();
        while let Some(mailbox) = seq.next_element()? {
            listed.push(mailbox);
        }
        Ok(Addresses(listed))
    }
}

impl<'de> Deserialize<'de> for Addresses {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Listed)
    }
}

impl JsonSchema for Addresses {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Addresses".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mailbox = generator.subschema_for::<Mailbox>();
        schemars::json_schema!({
            "description": "An address, or a list of addresses.",
            "anyOf": [mailbox, { "type": "array", "items": mailbox }]
        })
    }
}
