//! The requests GitLab's REST API takes, which its sources and stores share.

use herald_core::itself::USER_AGENT;
use herald_ports::Asking as _;
use lunarlight_forge::GITLAB_API;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};

use crate::link::NextPage;

/// GitLab.com's REST API.
pub const API: &str = GITLAB_API;

/// What GitLab's answers are called in an error.
pub const GITLAB: &str = "GitLab";

/// The variable naming the base URL of the REST API of the GitLab a CI/CD
/// job runs on, as GitLab sets it.
pub const CI_API_V4_URL: &str = "CI_API_V4_URL";

/// The variable naming the project a CI/CD job runs for, by its path, as
/// GitLab sets it.
pub const CI_PROJECT_PATH: &str = "CI_PROJECT_PATH";

/// The query parameter naming where a keyset-paginated listing goes on.
const PAGE_TOKEN: &str = "page_token=";

/// A request to GitLab's REST API at `url`, identified as herald's, and
/// carrying `token` as an access token in the OAuth-compliant header
/// GitLab takes.
#[must_use]
pub fn request(method: Method, url: String, token: Secret<String>) -> Request {
    Request::new(method, SecretText::plain(url))
        .identified(USER_AGENT)
        .bearing(token)
}

/// The `page_token` the next page a keyset-paginated `answer` to the page
/// asked for at `page` links to names: none where it links to no next
/// page, and an error where herald does not follow the next page, or it
/// names no `page_token`, or one carrying more than a URL's unreserved
/// bytes and percent-escapes.
///
/// # Errors
///
/// Where the next page's link names no `page_token` herald may send on.
pub fn next_page(answer: &Response, page: &str) -> Result<Option<String>, String> {
    let next = match crate::link::next_page(answer, page) {
        None => return Ok(None),
        Some(NextPage::At(next)) => Some(next),
        Some(NextPage::Unfollowed) => None,
    };
    let token = next
        .as_deref()
        .and_then(|next| next.split_once('?'))
        .and_then(|(_, query)| {
            query
                .split('&')
                .find_map(|param| param.strip_prefix(PAGE_TOKEN))
        })
        .filter(|token| {
            !token.is_empty()
                && token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-._~%".contains(&byte))
        })
        .ok_or("GitLab's next page names no page_token herald may send on")?;
    Ok(Some(token.to_owned()))
}

#[cfg(test)]
mod tests {
    use herald_core::itself::USER_AGENT;
    use lunarlight_http::Headers;

    use super::*;

    #[test]
    fn a_request_to_gitlab_carries_its_token_as_a_bearer() {
        let request = request(
            Method::Get,
            format!("{API}/projects/o%2Fr"),
            Secret::named("TOKEN", "t0ken-value"),
        );
        assert_eq!(
            request.to_string(),
            format!(
                "GET https://gitlab.com/api/v4/projects/o%2Fr\nUser-Agent: {USER_AGENT}\nAuthorization: Bearer [REDACTED:TOKEN]"
            )
        );
    }

    const PAGE: &str = "https://gitlab.example/api/v4/projects/1/repository/tree";

    fn linked(link: &str) -> Response {
        Response {
            most: usize::MAX,
            status: 200,
            headers: Headers::received(vec![("Link".to_owned(), link.to_owned())]),
            body: Some(Vec::new()),
        }
    }

    #[test]
    fn the_next_page_is_the_page_token_its_link_names() {
        let link = "<https://gitlab.example/api/v4/projects/1/repository/tree?id=1&page_token=abc123&pagination=keyset&per_page=100>; rel=\"next\"";
        assert_eq!(
            next_page(&linked(link), PAGE),
            Ok(Some("abc123".to_owned()))
        );
        let among = format!("<https://gitlab.example/x?page=1>; rel=\"first\", {link}");
        assert_eq!(
            next_page(&linked(&among), PAGE),
            Ok(Some("abc123".to_owned()))
        );
        assert_eq!(
            next_page(
                &linked("<https://gitlab.example/x?page_token=a%2Fb~c.d-e_f>; rel=\"next\""),
                PAGE
            ),
            Ok(Some("a%2Fb~c.d-e_f".to_owned()))
        );
    }

    #[test]
    fn no_next_link_is_the_last_page() {
        let unlinked = Response::new(200, Headers::new(), Vec::new());
        assert_eq!(next_page(&unlinked, PAGE), Ok(None));
        for link in [
            "<https://gitlab.example/x?page_token=a>; rel=\"prev\"",
            "<https://gitlab.example/x?page_token=a>",
            "https://gitlab.example/x?page_token=a; rel=\"next\"",
        ] {
            assert_eq!(next_page(&linked(link), PAGE), Ok(None), "{link}");
        }
    }

    #[test]
    fn a_next_link_with_no_page_token_herald_may_send_is_refused() {
        for link in [
            "<https://gitlab.example/x?page=2>; rel=\"next\"",
            "<https://gitlab.example/x>; rel=\"next\"",
            "<https://gitlab.example/x?page_token=>; rel=\"next\"",
            "<https://gitlab.example/x?page_token=a#b>; rel=\"next\"",
            "<https://gitlab.example/x?page_token=a b>; rel=\"next\"",
        ] {
            assert_eq!(
                next_page(&linked(link), PAGE),
                Err("GitLab's next page names no page_token herald may send on".to_owned()),
                "{link}"
            );
        }
    }

    #[test]
    fn a_next_link_is_read_against_the_page_and_one_at_another_origin_is_refused() {
        assert_eq!(
            next_page(&linked("<?page_token=b2&per_page=100>; rel=\"next\""), PAGE),
            Ok(Some("b2".to_owned()))
        );
        assert_eq!(
            next_page(
                &linked("<https://elsewhere.example/x?page_token=a>; rel=\"next\""),
                PAGE
            ),
            Err("GitLab's next page names no page_token herald may send on".to_owned())
        );
    }
}
