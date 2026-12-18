use herald_core::{Delivery, Profile, SecretRef, Symbols, WaitOptions};
use herald_kinds::{
    Checking, DestinationConfig, DestinationKind, Fault, Host, Permit, Placed, Placement, Placing,
    Reached, StandIn,
};
use lunarlight_secret::Secret;
use lunarlight_socket::Dial;
use lunarlight_url::Url;

use herald_oauth::microsoft::Cloud;

use lunarlight_mail::vendors::{
    GMAIL_API, MOST_GMAIL_BYTES, MOST_GRAPH_BYTES, MOST_MAILGUN_BYTES, MOST_POSTMARK_BYTES,
    MOST_POSTMARK_RECIPIENTS, MOST_RESEND_BYTES, MOST_RESEND_TO, MOST_SES_BYTES,
    MOST_SES_RECIPIENTS, POSTMARK_API, RESEND_API,
};
use lunarlight_mail::{Address, Mailbox, Recipients};

use crate::address::{host_name, unparsed};
use crate::copies::Copying;
use crate::email::{self, Addressing, Carrier, EMAIL, Email, UNCHECKED};
use crate::gmail::{GMAIL, Gmail, Grant, SEND_SCOPE};
use crate::graph::{GRAPH, GRAPH_MOST, Graph, Registered};
use crate::mailgun::{MAILGUN, Mailgun, hosted, regions};
use crate::message::MOST_BYTES;
use crate::options::{BlindCopies, DestinationOptions, GraphCloud, RouteOptions, Transport};
use crate::postmark::{POSTMARK, POSTMARK_NOTE, Postmark};
use crate::resend::{RESEND, RESEND_NOTE, Resend};
use crate::ses::{Credentials, SES, Ses, regional};
use crate::smtp::{MAIL_SCOPE, SMTP_BYTES, SMTP_PROVIDER, SMTPUTF8};

/// The kind of an email destination, as the config spells it.
pub const KIND: &str = "email";

/// The fewest bytes a config may bound a message to: room for its header
/// beside a part.
pub const FEWEST_BYTES: usize = 4_096;

/// The longest name of an Amazon SES configuration set
/// (<https://docs.aws.amazon.com/ses/latest/dg/quotas.html>, "Quotas
/// related to event publishing").
const SET_NAME: usize = 64;

/// The secrets an Amazon SES destination reads where its table names none.
const ACCESS_KEY_ID: &str = "AWS_ACCESS_KEY_ID";
const SECRET_ACCESS_KEY: &str = "AWS_SECRET_ACCESS_KEY";

/// The longest message stream id herald writes.
const STREAM_MOST: usize = 256;

/// The longest domain name (RFC 1035 §2.3.4: 255 bytes on the wire).
pub(crate) const DOMAIN_MOST: usize = 253;

/// The transports each key that is not every transport's belongs to.
const SES_ONLY: &[Transport] = &[Transport::Ses];
const MAILGUN_ONLY: &[Transport] = &[Transport::Mailgun];
const POSTMARK_ONLY: &[Transport] = &[Transport::Postmark];
const KEYED: &[Transport] = &[Transport::Mailgun, Transport::Resend];
const ENDPOINTED: &[Transport] = &[Transport::Ses, Transport::Postmark, Transport::Resend];
const REGIONED: &[Transport] = &[Transport::Ses, Transport::Mailgun];
const GRAPH_ONLY: &[Transport] = &[Transport::Graph];
const SIGNED_IN: &[Transport] = &[Transport::Gmail, Transport::Graph];
const OAUTH: &[Transport] = &[Transport::Gmail, Transport::Graph, Transport::Smtp];
const GOOGLE: &[Transport] = &[Transport::Gmail, Transport::Smtp];
const MICROSOFT: &[Transport] = &[Transport::Graph, Transport::Smtp];
pub(crate) const SMTP_ONLY: &[Transport] = &[Transport::Smtp];

/// Where Mailgun says it sends to and from addresses beyond ASCII: its
/// "Outgoing Messages (HTTP API)" among them.
const MAILGUN_UTF8: &str = "https://documentation.mailgun.com/docs/mailgun/user-manual/internationalization/internationalization";

/// Where Amazon SES says an address is ASCII alone: "The email address
/// string must be 7-bit ASCII."
const SES_ASCII: &str = "https://docs.aws.amazon.com/ses/latest/dg/send-email-raw.html";

/// What doctor says of a destination writing its blind copies in a `Bcc`
/// field.
pub const HEADER_NOTE: &str = "writes each route's blind copies in a Bcc field, as blind_copies = \"header\" says, and relies on its provider to remove the field before delivering the message: a provider that does not remove it shows every recipient the blind copies; set blind_copies = \"separate\" to send each blind copy a message of its own";

/// What doctor says of a Microsoft Graph destination.
pub const GRAPH_NOTE: &str = "signs in as an app, and an app granted Mail.Send as an application may send as any user of its tenant unless RBAC for Applications in Exchange Online scopes it to the mailboxes it sends from (https://learn.microsoft.com/en-us/exchange/permissions-exo/application-rbac)";

/// What doctor says of a Gmail destination signing in as a service account.
pub const DELEGATED_NOTE: &str = "signs in as a service account with domain-wide delegation, which may act for any user of its Workspace domain with each scope its administrator delegated (https://developers.google.com/identity/protocols/oauth2/service-account); delegate it";

impl Transport {
    /// The provider it names, as herald names it.
    #[must_use]
    pub const fn provider(self) -> &'static str {
        match self {
            Self::Ses => SES,
            Self::Mailgun => MAILGUN,
            Self::Gmail => GMAIL,
            Self::Graph => GRAPH,
            Self::Postmark => POSTMARK,
            Self::Resend => RESEND,
            Self::Smtp => SMTP_PROVIDER,
        }
    }

    /// Whether its provider reads a message's recipients from its fields
    /// alone: Gmail sends "to the recipients in the `To`, `Cc`, and `Bcc`
    /// headers"
    /// (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send>),
    /// and Microsoft Graph's `sendMail` takes the message alone
    /// (<https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http>).
    #[must_use]
    pub const fn fields_alone(self) -> bool {
        matches!(self, Self::Gmail | Self::Graph)
    }

    /// The page where its provider says it sends to and from addresses
    /// beyond ASCII; why herald writes none through it otherwise.
    ///
    /// # Errors
    ///
    /// Where its provider documents no such address.
    pub fn utf8(self) -> Result<&'static str, String> {
        match self {
            Self::Mailgun => Ok(MAILGUN_UTF8),
            Self::Smtp => Ok(SMTPUTF8),
            Self::Ses => Err(format!(
                "{SES} takes addresses of ASCII alone ({SES_ASCII})"
            )),
            Self::Gmail | Self::Graph | Self::Postmark | Self::Resend => Err(format!(
                "{}'s documentation of the API herald sends through states no support for \
                 addresses beyond ASCII",
                self.provider()
            )),
        }
    }

    /// The most bytes of a message its provider takes, on Microsoft Graph
    /// where `request_bytes` is unset.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        match self {
            Self::Ses => MOST_SES_BYTES,
            Self::Mailgun => MOST_MAILGUN_BYTES,
            Self::Gmail => MOST_GMAIL_BYTES,
            Self::Graph => MOST_GRAPH_BYTES,
            Self::Postmark => MOST_POSTMARK_BYTES,
            Self::Resend => MOST_RESEND_BYTES,
            Self::Smtp => SMTP_BYTES,
        }
    }

    /// The most recipients of a message its provider takes, where it
    /// documents fewer than herald writes.
    #[must_use]
    pub const fn most_recipients(self) -> Option<usize> {
        match self {
            Self::Ses => Some(MOST_SES_RECIPIENTS),
            Self::Postmark => Some(MOST_POSTMARK_RECIPIENTS),
            Self::Resend => Some(MOST_RESEND_TO),
            Self::Mailgun | Self::Gmail | Self::Graph | Self::Smtp => None,
        }
    }
}

impl DestinationOptions {
    /// The most bytes of a message.
    #[must_use]
    pub fn most(&self) -> usize {
        self.max_bytes.unwrap_or(MOST_BYTES).min(self.largest())
    }

    /// The most bytes of a message its transport sends in one request.
    #[must_use]
    pub fn largest(&self) -> usize {
        match (self.transport, self.request_bytes) {
            (Transport::Graph, Some(most)) if (FEWEST_BYTES..=GRAPH_MOST).contains(&most) => most,
            (transport, _) => transport.most_bytes(),
        }
    }

    /// The base URL its transport sends each message to, or signs in at
    /// where it sends by SMTP with a token; none where it sends by SMTP
    /// with a password.
    ///
    /// # Errors
    ///
    /// The key that is not written as it must be, and why.
    pub fn url(&self) -> Result<String, (&'static str, String)> {
        match self.transport {
            Transport::Smtp => Ok(self.smtp_base().unwrap_or_default()),
            Transport::Ses => self.ses_url(),
            Transport::Gmail => Ok(GMAIL_API.to_owned()),
            Transport::Graph => Ok(self.cloud().graph().to_owned()),
            Transport::Postmark => self.endpointed(POSTMARK_API),
            Transport::Resend => self.endpointed(RESEND_API),
            Transport::Mailgun => {
                let region = self.region.as_deref().ok_or((
                    "region",
                    format!(
                        "{MAILGUN} sends from the region its domain was made in; give {}",
                        regions()
                    ),
                ))?;
                hosted(region)
                    .map(str::to_owned)
                    .map_err(|why| ("region", why))
            }
        }
    }

    /// The base URL its provider is reached at: `endpoint`, where given,
    /// else `default`.
    fn endpointed(&self, default: &str) -> Result<String, (&'static str, String)> {
        match &self.endpoint {
            None => Ok(default.to_owned()),
            Some(endpoint) if base_url(endpoint) => Ok(endpoint.clone()),
            Some(_) => Err((
                "endpoint",
                format!("it is not an https URL of a host alone; give one, such as \"{default}\""),
            )),
        }
    }

    /// The base URL Amazon SES is reached at.
    fn ses_url(&self) -> Result<String, (&'static str, String)> {
        let region = self.region.as_deref().ok_or((
            "region",
            format!("{SES} sends from a region; give it, such as \"eu-west-1\""),
        ))?;
        let Some(endpoint) = &self.endpoint else {
            return regional(
                region,
                self.fips.unwrap_or_default(),
                self.dual_stack.unwrap_or_default(),
            );
        };
        if !region.is_empty()
            && region
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            if let Some(key) = [("fips", self.fips), ("dual_stack", self.dual_stack)]
                .iter()
                .find_map(|(key, given)| given.map(|_| *key))
            {
                return Err((key, "the endpoint names the host alone; drop it".to_owned()));
            }
            if base_url(endpoint) {
                return Ok(endpoint.clone());
            }
            return Err((
                "endpoint",
                "it is not an https URL of a host alone; give one, such as \
                 \"https://email.eu-west-1.amazonaws.com\""
                    .to_owned(),
            ));
        }
        Err((
            "region",
            "it is not a region; give one, such as \"eu-west-1\"".to_owned(),
        ))
    }

    /// The Microsoft cloud a Microsoft Graph app is registered in.
    #[must_use]
    pub fn cloud(&self) -> Cloud {
        match self.cloud.unwrap_or_default() {
            GraphCloud::Public => Cloud::Public,
            GraphCloud::GccHigh => Cloud::GccHigh,
            GraphCloud::Dod => Cloud::Dod,
            GraphCloud::China => Cloud::China,
        }
    }

    /// The mailbox each message is sent from on Gmail and Microsoft Graph:
    /// `user`, else `from`'s address.
    fn user(&self) -> String {
        self.user
            .clone()
            .unwrap_or_else(|| self.from.address().to_string())
    }

    /// Each key of transports other than its own that it gives, and the
    /// transports whose it is.
    fn foreign(&self) -> impl Iterator<Item = (&'static str, &'static [Transport])> {
        [
            ("region", self.region.is_some(), REGIONED),
            ("fips", self.fips.is_some(), SES_ONLY),
            ("dual_stack", self.dual_stack.is_some(), SES_ONLY),
            ("endpoint", self.endpoint.is_some(), ENDPOINTED),
            ("access_key_id", self.access_key_id.is_some(), SES_ONLY),
            (
                "secret_access_key",
                self.secret_access_key.is_some(),
                SES_ONLY,
            ),
            ("session_token", self.session_token.is_some(), SES_ONLY),
            (
                "configuration_set",
                self.configuration_set.is_some(),
                SES_ONLY,
            ),
            ("domain", self.domain.is_some(), MAILGUN_ONLY),
            ("api_key", self.api_key.is_some(), KEYED),
            ("server_token", self.server_token.is_some(), POSTMARK_ONLY),
            (
                "message_stream",
                self.message_stream.is_some(),
                POSTMARK_ONLY,
            ),
            ("require_tls", self.require_tls.is_some(), MAILGUN_ONLY),
            ("client_id", self.client_id.is_some(), OAUTH),
            ("client_secret", self.client_secret.is_some(), OAUTH),
            ("user", self.user.is_some(), SIGNED_IN),
            ("blind_copies", self.blind_copies.is_some(), SIGNED_IN),
            ("refresh_token", self.refresh_token.is_some(), GOOGLE),
            ("service_account", self.service_account.is_some(), GOOGLE),
            ("private_key", self.private_key.is_some(), GOOGLE),
            ("tenant", self.tenant.is_some(), MICROSOFT),
            ("cloud", self.cloud.is_some(), MICROSOFT),
            ("request_bytes", self.request_bytes.is_some(), GRAPH_ONLY),
            ("host", self.host.is_some(), SMTP_ONLY),
            ("port", self.port.is_some(), SMTP_ONLY),
            ("tls", self.tls.is_some(), SMTP_ONLY),
            ("auth", self.auth.is_some(), SMTP_ONLY),
            ("username", self.username.is_some(), SMTP_ONLY),
            ("password", self.password.is_some(), SMTP_ONLY),
            ("oauth", self.oauth.is_some(), SMTP_ONLY),
            ("resource", self.resource.is_some(), SMTP_ONLY),
            ("hello", self.hello.is_some(), SMTP_ONLY),
        ]
        .into_iter()
        .filter(|(_, given, owners)| *given && !owners.contains(&self.transport))
        .map(|(key, _, owners)| (key, owners))
    }

    /// Each key that is not written as it must be, and why.
    fn faults(&self) -> Vec<Fault> {
        let provider = self.transport.provider();
        let mut faults: Vec<Fault> = self
            .foreign()
            .map(|(key, owners)| {
                let owners: Vec<&str> = owners.iter().map(|owner| owner.provider()).collect();
                let owners = match owners.split_last() {
                    Some((last, rest)) if !rest.is_empty() => {
                        format!("{} and {last}", rest.join(", "))
                    }
                    _ => owners.concat(),
                };
                Fault::at(
                    key,
                    format!("{provider} takes no {key}, a key of {owners} alone; drop it"),
                )
            })
            .collect();
        faults.extend(self.url().err().map(|(key, why)| Fault::at(key, why)));
        let largest = self.largest();
        if let Some(most) = self.max_bytes
            && !(FEWEST_BYTES..=largest).contains(&most)
        {
            faults.push(Fault::at(
                "max_bytes",
                format!(
                    "{provider} takes messages of at most {largest} bytes, and a message needs at \
                     least {FEWEST_BYTES}; give a bound between them"
                ),
            ));
        }
        match self.transport {
            Transport::Ses => faults.extend(self.ses_faults()),
            Transport::Mailgun => faults.extend(self.mailgun_faults()),
            Transport::Gmail => faults.extend(self.gmail_faults()),
            Transport::Graph => faults.extend(self.graph_faults()),
            Transport::Postmark => faults.extend(self.postmark_faults()),
            Transport::Resend => faults.extend(self.resend_faults()),
            Transport::Smtp => faults.extend(self.smtp_faults()),
        }
        faults.extend(self.utf8_faults());
        faults
    }

    /// The fault of `key`, whose `mailboxes` it gives, where one holds
    /// characters beyond ASCII it does not allow; none where
    /// `utf8_addresses` is on, which is checked on its own.
    fn beyond_ascii<'m>(
        &self,
        key: &'static str,
        mailboxes: impl IntoIterator<Item = &'m Mailbox>,
    ) -> Option<Fault> {
        if self.utf8_addresses == Some(true) {
            return None;
        }
        mailboxes
            .into_iter()
            .any(|mailbox| !mailbox.address().is_ascii())
            .then(|| {
                Fault::at(
                    key,
                    format!(
                        "an address holds characters beyond ASCII before its @, which herald \
                         writes only where utf8_addresses = true on a transport whose provider \
                         documents them: {} ({MAILGUN_UTF8})",
                        Transport::Mailgun.provider()
                    ),
                )
            })
    }

    /// Each fault of its addresses beyond ASCII and of `utf8_addresses`.
    fn utf8_faults(&self) -> Vec<Fault> {
        let mut faults: Vec<Fault> = [
            ("from", Some(&self.from)),
            ("reply_to", self.reply_to.as_ref()),
        ]
        .into_iter()
        .filter_map(|(key, mailbox)| self.beyond_ascii(key, mailbox))
        .collect();
        if self.utf8_addresses == Some(true)
            && let Err(why) = self.transport.utf8()
        {
            faults.push(Fault::at("utf8_addresses", format!("{why}; drop it")));
        }
        faults
    }

    /// Each key Gmail needs that it leaves out or does not write as it
    /// must be, and why.
    fn gmail_faults(&self) -> Vec<Fault> {
        self.google_faults(GMAIL)
    }

    /// Each key signing in to Google for `provider` needs that it leaves
    /// out or does not write as it must be, and why: a refresh token with
    /// its client, or a service account with its key, never both.
    pub(crate) fn google_faults(&self, provider: &str) -> Vec<Fault> {
        let refreshing = self.refresh_token.is_some();
        let delegating = self.service_account.is_some() || self.private_key.is_some();
        let mut faults = Vec::new();
        match (refreshing, delegating) {
            (true, true) => faults.push(Fault::at(
                "refresh_token",
                format!(
                    "{provider} signs in with a refresh token or a service account, not both; drop one"
                ),
            )),
            (false, false) => faults.push(Fault::at(
                "refresh_token",
                format!(
                    "{provider} signs in with a refresh token or a Workspace service account; give \
                     refresh_token with client_id, or service_account with private_key"
                ),
            )),
            (true, false) => {
                if self.client_id.is_none() {
                    faults.push(Fault::at(
                        "client_id",
                        "a refresh token is exchanged as the OAuth client it was granted to; give \
                         its id",
                    ));
                }
                if self.user.is_some() {
                    faults.push(Fault::at(
                        "user",
                        "a refresh token sends as the user who granted it; drop user",
                    ));
                }
            }
            (false, true) => {
                for (key, given) in [
                    ("client_id", self.client_id.is_some()),
                    ("client_secret", self.client_secret.is_some()),
                ] {
                    if given {
                        faults.push(Fault::at(
                            key,
                            format!("a service account signs in with its key alone; drop {key}"),
                        ));
                    }
                }
                match self.service_account.as_deref().map(Address::parse) {
                    None => faults.push(Fault::at(
                        "service_account",
                        "give the service account's address, such as \
                         \"herald@project.iam.gserviceaccount.com\"",
                    )),
                    Some(Err(why)) => {
                        faults.push(Fault::at(
                            "service_account",
                            format!("the address {}", unparsed(&why)),
                        ));
                    }
                    Some(Ok(_)) => {}
                }
                if self.private_key.is_none() {
                    faults.push(Fault::at(
                        "private_key",
                        "a service account signs its sign-in with its private key; give the \
                         secret holding it, such as { secret = \"GMAIL_PRIVATE_KEY\" }",
                    ));
                }
                faults.extend(self.user_fault());
            }
        }
        faults
    }

    /// Each key Microsoft Graph needs that it leaves out or does not write
    /// as it must be, and why.
    fn graph_faults(&self) -> Vec<Fault> {
        let mut faults = self.app_faults();
        faults.extend(self.user_fault());
        if let Some(most) = self.request_bytes
            && !(FEWEST_BYTES..=GRAPH_MOST).contains(&most)
        {
            faults.push(Fault::at(
                "request_bytes",
                format!(
                    "Exchange Online takes messages of at most {GRAPH_MOST} bytes, and a message \
                     needs at least {FEWEST_BYTES}; give a bound between them"
                ),
            ));
        }
        faults
    }

    /// Each key a Microsoft app signing in needs that it leaves out or does
    /// not write as it must be, and why.
    pub(crate) fn app_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        match self.tenant.as_deref() {
            None => faults.push(Fault::at(
                "tenant",
                "an app signs in under its tenant; give its id or a domain of it, such as \
                 \"contoso.onmicrosoft.com\"",
            )),
            Some(tenant) if tenant.len() > DOMAIN_MOST || !host_name(tenant) => {
                faults.push(Fault::at(
                    "tenant",
                    "it is no tenant's id or domain; give one, such as \"contoso.onmicrosoft.com\"",
                ));
            }
            Some(_) => {}
        }
        if self.client_id.is_none() {
            faults.push(Fault::at(
                "client_id",
                "an app signs in by its app registration's id; give it",
            ));
        }
        if self.client_secret.is_none() {
            faults.push(Fault::at(
                "client_secret",
                "an app signs in with its client secret; give the secret holding it, such as \
                 { secret = \"GRAPH_CLIENT_SECRET\" }",
            ));
        }
        faults
    }

    /// The fault of `user`, where it is no address.
    fn user_fault(&self) -> Option<Fault> {
        let why = Address::parse(self.user.as_deref()?).err()?;
        Some(Fault::at("user", format!("the address {}", unparsed(&why))))
    }

    /// The fault of an Amazon SES configuration set it names, where its
    /// name is not one.
    fn ses_faults(&self) -> Option<Fault> {
        self.configuration_set
            .as_deref()
            .filter(|set| !set_name(set))
            .map(|_| {
                Fault::at(
                    "configuration_set",
                    format!(
                        "it is not a configuration set's name: at most {SET_NAME} letters, \
                         digits, hyphens and underscores"
                    ),
                )
            })
    }

    /// Each key Postmark needs that it leaves out or does not write as it
    /// must be, and why.
    fn postmark_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        if self.server_token.is_none() {
            faults.push(Fault::at(
                "server_token",
                format!(
                    "{POSTMARK} takes each message with a server token; give the secret holding \
                     it, such as {{ secret = \"POSTMARK_SERVER_TOKEN\" }}"
                ),
            ));
        }
        if let Some(stream) = &self.message_stream
            && !stream_id(stream)
        {
            faults.push(Fault::at(
                "message_stream",
                "it is not a message stream's id; give one, such as \"outbound\"",
            ));
        }
        faults
    }

    /// Each key Resend needs that it leaves out, and why.
    fn resend_faults(&self) -> Vec<Fault> {
        if self.api_key.is_some() {
            return Vec::new();
        }
        vec![Fault::at(
            "api_key",
            format!(
                "{RESEND} takes each message with an API key; give the secret holding it, such \
                 as {{ secret = \"RESEND_API_KEY\" }}"
            ),
        )]
    }

    /// Each key Mailgun needs that it leaves out or does not write as it
    /// must be, and why.
    fn mailgun_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        match self.domain.as_deref() {
            None => faults.push(Fault::at(
                "domain",
                format!("{MAILGUN} sends as a domain; give it, such as \"mg.example.org\""),
            )),
            Some(domain) if domain.len() > DOMAIN_MOST || !host_name(domain) => {
                faults.push(Fault::at(
                    "domain",
                    "it is not a domain's name; give one, such as \"mg.example.org\"",
                ));
            }
            Some(_) => {}
        }
        if self.api_key.is_none() {
            faults.push(Fault::at(
                "api_key",
                format!(
                    "{MAILGUN} takes each message with an API key; give the secret holding it, \
                     such as {{ secret = \"MAILGUN_API_KEY\" }}"
                ),
            ));
        }
        faults
    }

    /// It, each secret its table leaves unnamed named as AWS names it.
    fn named(mut self) -> Self {
        if self.transport != Transport::Ses {
            return self;
        }
        for (given, name) in [
            (&mut self.access_key_id, ACCESS_KEY_ID),
            (&mut self.secret_access_key, SECRET_ACCESS_KEY),
        ] {
            given.get_or_insert_with(|| SecretRef {
                secret: name.to_owned(),
            });
        }
        self
    }
}

impl RouteOptions {
    /// Whom its messages go to.
    ///
    /// # Errors
    ///
    /// Why they are not recipients herald sends to.
    pub fn recipients(&self) -> Result<Recipients, lunarlight_mail::Error> {
        Recipients::new(self.to.0.clone(), self.cc.0.clone(), self.bcc.0.clone())
    }
}

impl DestinationConfig for DestinationOptions {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn person(&self, id: &str) -> Result<(), String> {
        Address::parse(id)
            .map(|_| ())
            .map_err(|why| format!("a person is mailed at their address: {}", unparsed(&why)))
    }

    fn symbols_written(&self) -> Option<Symbols> {
        self.symbols
    }

    fn waits_written(&self) -> Option<WaitOptions> {
        self.waits
    }

    fn credential(&self) -> Option<&SecretRef> {
        match self.transport {
            Transport::Ses => self.secret_access_key.as_ref(),
            Transport::Mailgun | Transport::Resend => self.api_key.as_ref(),
            Transport::Gmail if self.service_account.is_some() => self.private_key.as_ref(),
            Transport::Gmail => self.refresh_token.as_ref(),
            Transport::Graph => self.client_secret.as_ref(),
            Transport::Postmark => self.server_token.as_ref(),
            Transport::Smtp => self.smtp_credential(),
        }
    }

    fn secret_refs(&self) -> Vec<&SecretRef> {
        self.access_key_id
            .iter()
            .chain(&self.secret_access_key)
            .chain(&self.session_token)
            .chain(&self.api_key)
            .chain(&self.server_token)
            .chain(&self.client_secret)
            .chain(&self.refresh_token)
            .chain(&self.private_key)
            .chain(&self.password)
            .collect()
    }

    fn reads(&self) -> Vec<&SecretRef> {
        match self.transport {
            Transport::Ses => self
                .access_key_id
                .iter()
                .chain(&self.session_token)
                .collect(),
            Transport::Gmail => self.client_secret.iter().collect(),
            Transport::Smtp if self.refresh_token.is_some() => self.client_secret.iter().collect(),
            Transport::Mailgun
            | Transport::Graph
            | Transport::Postmark
            | Transport::Resend
            | Transport::Smtp => Vec::new(),
        }
    }

    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.transport.fields_alone() && self.blind_copies == Some(BlindCopies::Header) {
            notes.push(format!("{HEADER_NOTE}."));
        }
        match self.transport {
            Transport::Graph => notes.push(format!("{GRAPH_NOTE}.")),
            Transport::Postmark => notes.push(format!("{POSTMARK_NOTE}.")),
            Transport::Resend => notes.push(format!("{RESEND_NOTE}.")),
            _ => {}
        }
        if self.service_account.is_some() {
            match self.transport {
                Transport::Gmail => notes.push(format!("{DELEGATED_NOTE} {SEND_SCOPE} alone.")),
                Transport::Smtp => notes.push(format!("{DELEGATED_NOTE} {MAIL_SCOPE} alone.")),
                _ => {}
            }
        }
        notes.extend(self.smtp_note());
        notes
    }

    fn profile(&self, placed: &Placed) -> Option<(Profile, Option<Profile>)> {
        placed.of::<RouteOptions>()?;
        Some((email::profile(self.most()), None))
    }

    fn public(&self, _: &Placed, _: &Delivery) -> Option<&'static str> {
        None
    }

    fn checking(&self, _: &Placed) -> Checking {
        Checking::Unchecked(UNCHECKED)
    }

    fn recalled(&self, written: &str) -> Option<Placed> {
        serde_json::from_str::<RouteOptions>(written)
            .ok()
            .filter(|route| route.recipients().is_ok())
            .map(Placed::new)
    }

    fn streams_to(&self) -> Option<Dial> {
        self.smtp_to()
    }

    fn reach(&self, placed: &Placed, base: &str, secret: Secret<String>) -> Option<Reached> {
        self.reach_reading(placed, base, (secret, Vec::new()))
    }

    fn reach_reading(
        &self,
        placed: &Placed,
        _: &str,
        (secret, read): (Secret<String>, Vec<Secret<String>>),
    ) -> Option<Reached> {
        let mut read = read.into_iter();
        let carrier: Carrier = match self.transport {
            Transport::Ses => Ses::new(
                &self.url().ok()?,
                self.region.as_deref()?,
                Credentials {
                    access_key_id: read.next()?,
                    secret_access_key: secret,
                    session_token: read.next(),
                },
                self.configuration_set.clone(),
            )
            .into(),
            Transport::Mailgun => Mailgun::new(&self.url().ok()?, self.domain.as_deref()?, secret)
                .requiring_tls(self.require_tls.unwrap_or_default())
                .into(),
            Transport::Gmail => Gmail::new(match self.service_account.clone() {
                Some(service_account) => Grant::Delegated {
                    service_account,
                    user: self.user(),
                    private_key: secret,
                },
                None => Grant::Refresh {
                    client_id: self.client_id.clone()?,
                    client_secret: read.next(),
                    refresh_token: secret,
                },
            })
            .into(),
            Transport::Postmark => Postmark::new(&self.url().ok()?, secret)
                .streaming(self.message_stream.clone())
                .into(),
            Transport::Resend => Resend::new(&self.url().ok()?, secret).into(),
            Transport::Smtp => self.smtp(secret, read.next())?.into(),
            Transport::Graph => Graph::new(
                Registered {
                    cloud: self.cloud(),
                    tenant: self.tenant.clone()?,
                    client_id: self.client_id.clone()?,
                    client_secret: secret,
                },
                &self.user(),
            )
            .into(),
        };
        self.reached(placed, carrier)
    }
}

impl DestinationOptions {
    /// How each step's messages go to the route `route`: one to each
    /// recipient where it says so; where its transport reads recipients
    /// from the fields alone, as `blind_copies` says; one to them all
    /// otherwise.
    fn copying(&self, route: &RouteOptions) -> Copying {
        if route.separately == Some(true) {
            return Copying::Separately;
        }
        if !self.transport.fields_alone() {
            return Copying::Together;
        }
        match self.blind_copies.unwrap_or_default() {
            BlindCopies::Refuse => Copying::Together,
            BlindCopies::Separate => Copying::BlindApart,
            BlindCopies::Header => Copying::BlindNamed,
        }
    }

    /// It, mailing the route `placed` through `carrier`.
    fn reached(&self, placed: &Placed, carrier: impl Into<Carrier>) -> Option<Reached> {
        let route = placed.of::<RouteOptions>()?;
        let addressing = Addressing {
            from: self.from.clone(),
            reply_to: self.reply_to.clone(),
            recipients: route.recipients().ok()?,
            most: self.most(),
        };
        Some(Reached::new(
            Email::new(addressing, carrier)
                .copying(self.copying(route))
                .waiting(self.waits()),
        ))
    }
}

impl Placement for RouteOptions {
    fn written(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    fn place(&self) -> Option<&str> {
        None
    }
}

/// Email, as a kind of destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailKind {}

impl DestinationKind for EmailKind {
    const NAME: &str = KIND;
    const DESCRIPTION: &str = "Email, one message per announcement, through Amazon SES, Mailgun, Gmail, Microsoft Graph, Postmark, Resend or an SMTP server.";
    const LABEL: &str = EMAIL;
    const ROUTE: &str = "EmailRoute";
    const ROUTE_DESCRIPTION: &str = "A route to an email destination: whom its messages go to.";
    const PERMITS: &[Permit] = crate::declared::PERMITS;
    const HOSTS: &[Host] = crate::declared::HOSTS;
    const CARRIES: &[&str] = crate::declared::CARRIES;
    const PRESET_WRITES: &[&str] = &["separately"];
    const PRESET_REFUSES: &[&str] = &["to", "cc", "bcc"];
    const STAND_INS: &[StandIn] = crate::stand_ins::DESTINATION;
    const ROUTE_STAND_INS: &[StandIn] = crate::stand_ins::ROUTE;

    type Options = DestinationOptions;
    type Route = RouteOptions;

    const FIRST_RUN: &[herald_kinds::Variant] = crate::first_run::VARIANTS;

    fn checked(
        options: DestinationOptions,
        _read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Result<(DestinationOptions, Vec<Fault>), Fault> {
        let faults = options.faults();
        Ok((options.named(), faults))
    }

    fn placed(options: &DestinationOptions, route: &RouteOptions, _: Placing<'_>) -> Vec<Fault> {
        let transport = options.transport;
        let mut faults = match (route.recipients(), transport.most_recipients()) {
            (Err(why), _) => vec![Fault::here(format!("the route {}", unparsed(&why)))],
            (Ok(recipients), Some(most)) if recipients.envelope().count() > most => {
                vec![Fault::here(format!(
                    "the route names more than the {most} recipients {} takes in one message, \
                     `to`, `cc` and `bcc` together",
                    transport.provider()
                ))]
            }
            (Ok(_), _) => Vec::new(),
        };
        if !route.bcc.is_empty()
            && options.copying(route) == Copying::Together
            && transport.fields_alone()
        {
            faults.push(Fault::at(
                "bcc",
                format!(
                    "{provider} sends a message to the addresses its fields name alone, so a \
                     blind copy would stand in a Bcc field; set blind_copies = \"separate\" on \
                     the destination to send each blind copy a message of its own, or \"header\" \
                     to rely on {provider} to remove the field, or separately = true on the route",
                    provider = transport.provider()
                ),
            ));
        }
        faults.extend(
            [("to", &route.to), ("cc", &route.cc), ("bcc", &route.bcc)]
                .into_iter()
                .filter_map(|(key, listed)| options.beyond_ascii(key, &listed.0)),
        );
        faults
    }
}

/// Whether `set` is written as a configuration set's name.
fn set_name(set: &str) -> bool {
    (1..=SET_NAME).contains(&set.len())
        && set
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Whether `base` is an https URL of a host, with a path at most: no
/// credentials, query or fragment.
pub(crate) fn base_url(base: &str) -> bool {
    Url::parse(base).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.userinfo().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    })
}

/// Whether `id` may be a Postmark message stream's id, whose characters
/// Postmark's documentation does not state: printable ASCII with no space,
/// at most [`STREAM_MOST`] bytes.
fn stream_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= STREAM_MOST && id.bytes().all(|byte| byte.is_ascii_graphic())
}
