use std::net::IpAddr;

use herald_core::SecretRef;
use herald_kinds::Fault;
use herald_oauth::google;
use herald_ports::{Opening, loopback};
use lunarlight_mail::{Address, Mechanism};
use lunarlight_secret::Secret;
use lunarlight_socket::Dial;

use super::{EXCHANGE, Login, Oauth, Smtp, port};
use crate::address::{host_name, unparsed};
use crate::config::{DOMAIN_MOST, base_url};
use crate::gmail::Grant;
use crate::graph::Registered;
use crate::options::{DestinationOptions, GraphCloud, SmtpAuth, SmtpOauth, SmtpTls, Transport};

/// The most bytes of a user name herald signs in with: the 255 a server
/// must take (RFC 4616 §2).
pub const USERNAME_MOST: usize = 255;

/// What an app that signs in to Exchange Online by SMTP may send as.
pub const SEND_AS_APP_NOTE: &str = "signs in as an app with SMTP.SendAsApp, which sends from each mailbox Exchange Online grants the app's service principal (https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth)";

/// The keys of a sign-in by token, Microsoft's and Google's.
const TOKEN_KEYS: [&str; 8] = [
    "tenant",
    "client_id",
    "client_secret",
    "cloud",
    "resource",
    "refresh_token",
    "service_account",
    "private_key",
];

/// Whether `host` names a host: a host name, or an IP address.
fn host_or_address(host: &str) -> bool {
    (host.len() <= DOMAIN_MOST && host_name(host)) || host.parse::<IpAddr>().is_ok()
}

/// Whether `username` may be signed in with: at most [`USERNAME_MOST`]
/// bytes and no control character, which would end its line or its
/// XOAUTH2 field.
fn signable(username: &str) -> bool {
    !username.is_empty()
        && username.len() <= USERNAME_MOST
        && !username.chars().any(char::is_control)
}

impl DestinationOptions {
    /// How a session with its SMTP server opens.
    #[must_use]
    pub fn smtp_opening(&self) -> Opening {
        match self.tls.unwrap_or_default() {
            SmtpTls::Implicit => Opening::Tls,
            SmtpTls::Starttls => Opening::StartTls,
            SmtpTls::None => Opening::Plain,
        }
    }

    /// The host and port of its SMTP server and how a session with it
    /// opens, where it sends by SMTP.
    fn smtp_place(&self) -> Option<(&str, u16, Opening)> {
        let host = self
            .host
            .as_deref()
            .filter(|_| self.transport == Transport::Smtp)?;
        let opening = self.smtp_opening();
        Some((host, self.port.unwrap_or_else(|| port(opening)), opening))
    }

    /// Where a session with its SMTP server connects and how it opens,
    /// where it sends by SMTP to a host a connection can be made to.
    #[must_use]
    pub fn smtp_to(&self) -> Option<Dial> {
        let (host, port, opening) = self.smtp_place()?;
        opening.dial(host, port).ok()
    }

    /// The name it greets its SMTP server with: `hello`, else the domain of
    /// `from`.
    fn smtp_hello(&self) -> String {
        self.hello
            .clone()
            .unwrap_or_else(|| self.from.address().domain().to_owned())
    }

    /// The base URL of the sign-in its SMTP token comes from, where it
    /// signs in by XOAUTH2.
    pub(crate) fn smtp_base(&self) -> Option<String> {
        match (self.auth.unwrap_or_default(), self.oauth?) {
            (SmtpAuth::Xoauth2, SmtpOauth::Microsoft) => Some(self.cloud().login().to_owned()),
            (SmtpAuth::Xoauth2, SmtpOauth::Google) => Some(google::TOKEN_URL.to_owned()),
            _ => None,
        }
    }

    /// The secret that proves it to its SMTP server: the password, or the
    /// app's client secret, refresh token or service account's key its
    /// token is asked with.
    pub(crate) fn smtp_credential(&self) -> Option<&SecretRef> {
        match (self.auth.unwrap_or_default(), self.oauth) {
            (SmtpAuth::Plain | SmtpAuth::Login, _) => self.password.as_ref(),
            (SmtpAuth::Xoauth2, Some(SmtpOauth::Microsoft)) => self.client_secret.as_ref(),
            (SmtpAuth::Xoauth2, Some(SmtpOauth::Google)) if self.service_account.is_some() => {
                self.private_key.as_ref()
            }
            (SmtpAuth::Xoauth2, Some(SmtpOauth::Google)) => self.refresh_token.as_ref(),
            (SmtpAuth::Xoauth2, None) => None,
        }
    }

    /// What doctor says of how it signs in to its SMTP server, where it
    /// signs in as a Microsoft app.
    pub(crate) fn smtp_note(&self) -> Option<String> {
        (self.transport == Transport::Smtp
            && self.auth == Some(SmtpAuth::Xoauth2)
            && self.oauth == Some(SmtpOauth::Microsoft))
        .then(|| format!("{SEND_AS_APP_NOTE}."))
    }

    /// The user name it signs in with by XOAUTH2: `username`, else the
    /// address of `from`.
    fn mailbox(&self) -> String {
        self.username
            .clone()
            .unwrap_or_else(|| self.from.address().to_string())
    }

    /// Each key sending by SMTP needs that it leaves out or does not write
    /// as it must be, and why.
    pub(crate) fn smtp_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        match self.host.as_deref() {
            None => faults.push(Fault::at(
                "host",
                "an SMTP server is reached at its host; give it, such as \"smtp.example.org\"",
            )),
            Some(host) if !host_or_address(host) => faults.push(Fault::at(
                "host",
                "it is not a host's name or address; give one, such as \"smtp.example.org\"",
            )),
            Some(host) if self.tls == Some(SmtpTls::None) && !loopback(host) => {
                faults.push(Fault::at(
                    "tls",
                    "a plain session is taken to a loopback host alone, such as a local test \
                     server; set tls to \"implicit\" or \"starttls\"",
                ));
            }
            Some(_) => {}
        }
        if self.port == Some(0) {
            faults.push(Fault::at("port", "port 0 is no port; give the server's"));
        }
        if let Some(hello) = &self.hello
            && !(hello.len() <= DOMAIN_MOST && host_name(hello))
        {
            faults.push(Fault::at(
                "hello",
                "it is not a host's name; give one, such as \"herald.example.org\"",
            ));
        }
        match self.auth.unwrap_or_default() {
            SmtpAuth::Plain | SmtpAuth::Login => faults.extend(self.password_faults()),
            SmtpAuth::Xoauth2 => faults.extend(self.token_faults()),
        }
        faults
    }

    /// Each fault of signing in with a password.
    fn password_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        match self.username.as_deref() {
            None => faults.push(Fault::at(
                "username",
                "a password signs in as a user; give the user name",
            )),
            Some(username) if !signable(username) => faults.push(Fault::at(
                "username",
                format!("a user name holds at most {USERNAME_MOST} bytes and no control character"),
            )),
            Some(_) => {}
        }
        if self.password.is_none() {
            faults.push(Fault::at(
                "password",
                "give the secret holding the password, such as { secret = \"SMTP_PASSWORD\" }",
            ));
        }
        let oauth = self.oauth.is_some().then_some("oauth");
        faults.extend(oauth.into_iter().chain(self.given(&TOKEN_KEYS)).map(|key| {
            Fault::at(
                key,
                format!("a password signs in alone; drop {key}, or set auth = \"xoauth2\""),
            )
        }));
        faults
    }

    /// Each fault of signing in with a token.
    fn token_faults(&self) -> Vec<Fault> {
        let mut faults = Vec::new();
        if self.password.is_some() {
            faults.push(Fault::at(
                "password",
                "xoauth2 signs in with a token; drop password",
            ));
        }
        if let Some(username) = &self.username
            && let Err(why) = Address::parse(username)
        {
            faults.push(Fault::at(
                "username",
                format!(
                    "xoauth2 signs in as a mailbox, and the address {}",
                    unparsed(&why)
                ),
            ));
        }
        let (own, foreign): (Vec<Fault>, &[&str]) = match self.oauth {
            None => {
                faults.push(Fault::at(
                    "oauth",
                    "xoauth2 signs in with a token; name where it comes from, oauth = \
                     \"microsoft\" or \"google\"",
                ));
                return faults;
            }
            Some(SmtpOauth::Microsoft) => (
                self.app_faults()
                    .into_iter()
                    .chain(self.resource_fault())
                    .collect(),
                &["refresh_token", "service_account", "private_key"],
            ),
            Some(SmtpOauth::Google) => (
                self.google_faults("SMTP by Google"),
                &["tenant", "cloud", "resource"],
            ),
        };
        faults.extend(own);
        faults.extend(self.given(foreign).into_iter().map(|key| {
            Fault::at(
                key,
                format!("the sign-in oauth names takes no {key}; drop it"),
            )
        }));
        faults
    }

    /// The fault of the resource a Microsoft app's token is for: one given
    /// that is no URL, or none given beyond Microsoft's public cloud.
    fn resource_fault(&self) -> Option<Fault> {
        match (&self.resource, self.cloud.unwrap_or_default()) {
            (Some(resource), _) if !base_url(resource) => Some(Fault::at(
                "resource",
                format!("it is not an https URL of a host alone; give one, such as \"{EXCHANGE}\""),
            )),
            (None, cloud) if cloud != GraphCloud::Public => Some(Fault::at(
                "resource",
                "Microsoft's page on signing in to SMTP names the resource of its public cloud \
                 alone; give the resource of Exchange Online in this cloud",
            )),
            _ => None,
        }
    }

    /// Each of `keys` it gives, of the keys of a sign-in by token.
    fn given(&self, keys: &[&str]) -> Vec<&'static str> {
        [
            ("tenant", self.tenant.is_some()),
            ("client_id", self.client_id.is_some()),
            ("client_secret", self.client_secret.is_some()),
            ("cloud", self.cloud.is_some()),
            ("resource", self.resource.is_some()),
            ("refresh_token", self.refresh_token.is_some()),
            ("service_account", self.service_account.is_some()),
            ("private_key", self.private_key.is_some()),
        ]
        .into_iter()
        .filter(|(key, given)| *given && keys.contains(key))
        .map(|(key, _)| key)
        .collect()
    }

    /// Its SMTP server, signed in to with `secret`, its credential, and
    /// `read`, a Google client's secret where it is read beside it.
    pub(crate) fn smtp(
        &self,
        secret: Secret<String>,
        read: Option<Secret<String>>,
    ) -> Option<Smtp> {
        let (host, port, opening) = self.smtp_place()?;
        let login = match self.auth.unwrap_or_default() {
            SmtpAuth::Plain => Login::Password {
                mechanism: Mechanism::Plain,
                username: self.username.clone()?,
                password: secret,
            },
            SmtpAuth::Login => Login::Password {
                mechanism: Mechanism::Login,
                username: self.username.clone()?,
                password: secret,
            },
            SmtpAuth::Xoauth2 => Login::Oauth {
                username: self.mailbox(),
                oauth: match self.oauth? {
                    SmtpOauth::Microsoft => Oauth::Microsoft {
                        app: Registered {
                            cloud: self.cloud(),
                            tenant: self.tenant.clone()?,
                            client_id: self.client_id.clone()?,
                            client_secret: secret,
                        },
                        resource: self.resource.clone().unwrap_or_else(|| EXCHANGE.to_owned()),
                    },
                    SmtpOauth::Google => Oauth::Google(match self.service_account.clone() {
                        Some(service_account) => Grant::Delegated {
                            service_account,
                            user: self.mailbox(),
                            private_key: secret,
                        },
                        None => Grant::Refresh {
                            client_id: self.client_id.clone()?,
                            client_secret: read,
                            refresh_token: secret,
                        },
                    }),
                },
            },
        };
        Some(Smtp::new(host, port, opening, &self.smtp_hello(), login))
    }
}
