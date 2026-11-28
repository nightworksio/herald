//! Google's sign-in: a refresh token exchanged for an access token, or a
//! service account's signed assertion acting for a user of its Workspace
//! domain.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use herald_ports::{Request, Secret};
use jiff::{SignedDuration, Timestamp};
use serde_json::json;

use crate::{asking, form};

/// Google's sign-in service, as a refusal names it.
pub const SIGN_IN: &str = "Google's sign-in service";

/// Where every Google token is asked for
/// (<https://developers.google.com/identity/protocols/oauth2/web-server>,
/// "Refreshing an access token";
/// <https://developers.google.com/identity/protocols/oauth2/service-account>,
/// whose assertion's `aud` is "always" this URL).
pub const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

/// The longest a token is held, and the longest an assertion is valid:
/// "a maximum of 1 hour after the issued time" (the service account page).
pub const LIFETIME: SignedDuration = SignedDuration::from_secs(3600);

/// The grant a signed assertion is exchanged by (the service account page).
const JWT_BEARER: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

/// The header of every assertion: RS256, the one algorithm Google takes
/// (the service account page, "only one value").
const HEADER: &str = r#"{"alg":"RS256","typ":"JWT"}"#;

/// The sign-in exchanging `refresh_token` for an access token, as the
/// OAuth client `client_id` with its `client_secret` where it has one,
/// its body sealed.
#[must_use]
pub fn refreshing(
    client_id: &str,
    client_secret: Option<&Secret>,
    refresh_token: &Secret,
) -> Request {
    let mut fields = vec![
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token.expose()),
    ];
    if let Some(secret) = client_secret {
        fields.push(("client_secret", secret.expose()));
    }
    asking(TOKEN_URL.to_owned(), form(&fields))
}

/// What a service account asserts, for a token acting for one user.
#[derive(Debug, Clone, Copy)]
pub struct Assertion<'a> {
    /// The service account's address, which issues it.
    pub issuer: &'a str,
    /// The user it acts for, by domain-wide delegation.
    pub subject: &'a str,
    /// The scopes its token is for, joined by spaces.
    pub scope: &'a str,
    /// When it is issued.
    pub issued: Timestamp,
}

impl Assertion<'_> {
    /// What is signed: its header and claims, each JSON in base64url,
    /// joined by a dot; it lasts [`LIFETIME`].
    #[must_use]
    pub fn signing_input(&self) -> String {
        let issued = self.issued.as_second();
        let claims = json!({
            "iss": self.issuer,
            "scope": self.scope,
            "aud": TOKEN_URL,
            "exp": issued.saturating_add(LIFETIME.as_secs()),
            "iat": issued,
            "sub": self.subject,
        });
        format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(HEADER),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        )
    }
}

/// The sign-in exchanging the assertion `signing_input`, signed as
/// `signature`, for an access token, its body sealed.
#[must_use]
pub fn asserting(signing_input: &str, signature: &[u8]) -> Request {
    let assertion = format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature));
    asking(
        TOKEN_URL.to_owned(),
        form(&[("grant_type", JWT_BEARER), ("assertion", &assertion)]),
    )
}
