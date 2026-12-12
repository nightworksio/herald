//! Google's sign-in: a refresh token exchanged for an access token, or a
//! service account's signed assertion acting for a user of its Workspace
//! domain.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use herald_lunarlight::secret_to_lunarlight;
use herald_ports::{Request, Secret};
use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::Algorithm;
use lunarlight_oauth::{Client, Grant};

use crate::{presenting, unbridged};

/// Google's sign-in service, as a refusal names it.
pub const SIGN_IN: &str = "Google's sign-in service";

pub use lunarlight_oauth::vendors::google::TOKEN_URL;

/// The longest a token is held, and the longest an assertion is valid:
/// "a maximum of 1 hour after the issued time" (the service account page).
pub const LIFETIME: SignedDuration = SignedDuration::from_secs(3600);

/// The order an assertion's claims are signed in.
const CLAIMS: [&str; 6] = ["aud", "exp", "iat", "iss", "scope", "sub"];

/// The sign-in exchanging `refresh_token` for an access token, as the
/// OAuth client `client_id` with its `client_secret` where it has one,
/// its body sealed.
///
/// # Errors
///
/// Why Lunarlight writes no such request.
pub fn refreshing(
    client_id: &str,
    client_secret: Option<&Secret>,
    refresh_token: &Secret,
) -> Result<Request, String> {
    let held = |secret: &Secret| secret_to_lunarlight(secret).map_err(unbridged);
    let client = match client_secret {
        Some(secret) => Client::post(client_id, held(secret)?),
        None => Client::public(client_id),
    };
    presenting(
        Grant::refresh(held(refresh_token)?),
        &["grant_type", "client_id", "refresh_token", "client_secret"],
        TOKEN_URL,
        &client,
    )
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
    ///
    /// # Errors
    ///
    /// Where its issuer or subject is empty, or it ends past the last
    /// second a timestamp holds.
    pub fn signing_input(&self) -> Result<String, String> {
        lunarlight_oauth::Assertion::new(
            self.issuer,
            self.subject,
            TOKEN_URL,
            self.issued,
            LIFETIME.unsigned_abs(),
        )
        .claim("scope", self.scope)
        .order(&CLAIMS)
        .signing_input(Algorithm::RsaPkcs1Sha256)
        .map_err(|refused| refused.to_string())
    }
}

/// The sign-in exchanging the assertion `signing_input`, signed as
/// `signature`, for an access token, its body sealed.
///
/// # Errors
///
/// Why Lunarlight writes no such request.
pub fn asserting(signing_input: &str, signature: &[u8]) -> Result<Request, String> {
    let assertion = format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(signature));
    presenting(
        Grant::jwt_bearer(lunarlight_secret::Secret::new(assertion)),
        &["grant_type", "assertion"],
        TOKEN_URL,
        &Client::unnamed(),
    )
}
