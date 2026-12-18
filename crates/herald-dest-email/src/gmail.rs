use std::sync::Arc;

use herald_core::itself::USER_AGENT;
use herald_core::{Sent, Waits};
use herald_kinds::Probe;
use herald_oauth::google::{self, Assertion};
use herald_oauth::{Held, Service};
use herald_ports::{Answered as _, Answering as _, Unread, signature};
use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, DynSigner};
use lunarlight_http::{DynHttp, Request, Response};
use lunarlight_mail::Message;
use lunarlight_mail::vendors::{Api, Extras, GMAIL_API};
use lunarlight_secret::Secret;
use serde_json::Value;

use crate::answered::{refused, sent};

/// Gmail, as herald names it.
pub(crate) const GMAIL: &str = "Gmail";

/// The scope a service account's token is asked for: the least of those
/// `users.messages.send` takes.
pub const SEND_SCOPE: &str = "https://www.googleapis.com/auth/gmail.send";

/// Google's sign-in, its token named as the Gmail sender's.
const SERVICE: Service = Service {
    name: google::SIGN_IN,
    token: "GMAIL_SENDER_TOKEN",
    longest: google::LIFETIME,
};

/// How a Gmail destination gets its token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    /// A refresh token the sending user granted an OAuth client.
    Refresh {
        /// The client's id.
        client_id: String,
        /// The client's secret, where it has one.
        client_secret: Option<Secret<String>>,
        /// The refresh token.
        refresh_token: Secret<String>,
    },
    /// A Workspace service account acting for the sending user by
    /// domain-wide delegation.
    Delegated {
        /// The service account's address.
        service_account: String,
        /// The user it acts for.
        user: String,
        /// Its private key, PKCS#8 PEM.
        private_key: Secret<String>,
    },
}

impl Grant {
    /// The sign-in it makes at `now` for a token to `scope`, signed through
    /// `signer` where it is a service account's.
    pub(crate) async fn signing_in(
        &self,
        scope: &str,
        signer: &dyn DynSigner,
        now: Timestamp,
    ) -> Result<Request, String> {
        match self {
            Self::Refresh {
                client_id,
                client_secret,
                refresh_token,
            } => google::refreshing(client_id, client_secret.as_ref(), refresh_token),
            Self::Delegated {
                service_account,
                user,
                private_key,
            } => {
                let input = Assertion {
                    issuer: service_account,
                    subject: user,
                    scope,
                    issued: now,
                }
                .signing_input()?;
                let signature = signature(
                    signer,
                    Algorithm::RsaPkcs1Sha256,
                    private_key,
                    input.as_bytes(),
                )
                .await
                .map_err(|error| format!("the service account's key could not sign: {error}"))?;
                google::asserting(&input, &signature)
            }
        }
    }
}

/// Gmail, sending as one user with the token its grant gives, held in
/// memory alone.
#[derive(Debug, Clone)]
pub struct Gmail {
    grant: Grant,
    held: Arc<Held>,
    bases: Vec<String>,
}

impl PartialEq for Gmail {
    fn eq(&self, other: &Self) -> bool {
        self.grant == other.grant && Arc::ptr_eq(&self.held, &other.held)
    }
}

impl Eq for Gmail {}

impl Gmail {
    /// Gmail, signing in as `grant` says.
    #[must_use]
    pub fn new(grant: Grant) -> Self {
        Self {
            grant,
            held: Arc::default(),
            bases: [google::TOKEN_URL, GMAIL_API].map(str::to_owned).to_vec(),
        }
    }

    /// The base URLs its requests reach, and no other: Google's sign-in
    /// and Gmail's.
    #[must_use]
    pub fn bases(&self) -> &[String] {
        &self.bases
    }

    /// The sign-in its grant makes at `now`, signed through `signer` where
    /// it is a service account's.
    async fn signing_in(&self, signer: &dyn DynSigner, now: Timestamp) -> Result<Request, String> {
        self.grant.signing_in(SEND_SCOPE, signer, now).await
    }

    /// Sends `message`, of at most `most` bytes, at `now`, signing in first
    /// where it holds no token, and reads the answer.
    ///
    /// # Errors
    ///
    /// When a request got no response at all.
    pub async fn send(
        &self,
        http: &dyn DynHttp,
        (message, most): (&Message, usize),
        (signer, now): (&dyn DynSigner, Timestamp),
        waits: Waits,
    ) -> Result<Sent, Unread> {
        let token = match SERVICE
            .token(&self.held, (http, now, waits), || {
                self.signing_in(signer, now)
            })
            .await?
        {
            Ok(token) => token,
            Err(unsigned) => return Ok(Sent::Refused(SERVICE.unsigned(unsigned))),
        };
        let written = Api::gmail_me(token).and_then(|api| {
            let api = api.identified(USER_AGENT).most(most);
            Ok((api.request(message, &Extras::new())?, api))
        });
        let (request, api) = match written {
            Ok(written) => written,
            Err(error) => return Ok(refused(&error, waits)),
        };
        let answer = http.send_boxed(request).await?;
        Ok(sent(&api, &answer, waits))
    }

    /// Whether Google gives its grant a token, asked at `now`, sending
    /// nothing.
    pub async fn probe(&self, http: &dyn DynHttp, signer: &dyn DynSigner, now: Timestamp) -> Probe {
        let request = match self.signing_in(signer, now).await {
            Ok(request) => request,
            Err(why) => return Probe::Credential(why),
        };
        match http.answer(request).await {
            Ok(answer) => SERVICE
                .probed(answer)
                .map_or_else(Probe::Credential, |()| Probe::Taken),
            Err(error) => Probe::credential(google::SIGN_IN, &Err(error)),
        }
    }
}

/// Whether `answer`, a client error, is Google's own: a JSON object whose
/// `error` names its `code`
/// (<https://docs.cloud.google.com/apis/design/errors>).
pub(crate) fn declines(answer: &Response) -> bool {
    answer.is_json()
        && serde_json::from_slice::<Value>(answer.whole()).is_ok_and(|said| {
            said.get("error")
                .and_then(|error| error.get("code"))
                .is_some_and(Value::is_number)
        })
}
