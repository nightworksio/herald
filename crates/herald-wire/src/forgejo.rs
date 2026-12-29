//! The requests Forgejo's API takes, which its sources and stores share.

use lunarlight_forge::CODEBERG_API;
use lunarlight_http::Request;
use lunarlight_secret::{Secret, SecretText};

/// Codeberg's API, the Forgejo most projects are on.
pub const API: &str = CODEBERG_API;

/// `request` carrying `token` as Forgejo's API takes one.
#[must_use]
pub fn authorized(request: Request, token: Secret<String>) -> Request {
    request.header(
        "Authorization",
        SecretText::plain("token ").and_secret(token),
    )
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;

    use super::*;

    #[test]
    fn a_request_to_forgejo_carries_its_token_as_forgejo_takes_one() {
        let asked = Request::new(Method::Get, SecretText::plain(format!("{API}/repos/o/r")));
        assert_eq!(
            authorized(asked, Secret::named("TOKEN", "t0ken-value")).to_string(),
            "GET https://codeberg.org/api/v1/repos/o/r\nAuthorization: token [REDACTED:TOKEN]"
        );
    }
}
