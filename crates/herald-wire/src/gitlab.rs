//! The requests GitLab's REST API takes, which its sources and stores share.

use herald_ports::{Method, Request, Secret, SecretText};

/// GitLab.com's REST API.
pub const API: &str = "https://gitlab.com/api/v4";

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
pub fn request(method: Method, url: String, token: Secret) -> Request {
    Request::new(method, SecretText::plain(url))
        .identified()
        .bearer(token)
}

/// The `page_token` a keyset-paginated answer's `link` header names for
/// its next page: none where it names no next page, and an error where
/// the next page names no `page_token`, or one carrying more than a URL's
/// unreserved bytes and percent-escapes.
///
/// # Errors
///
/// Where the next page's link names no `page_token` herald may send on.
pub fn next_page(link: Option<&str>) -> Result<Option<String>, String> {
    let Some(next) = link
        .into_iter()
        .flat_map(|link| link.split(','))
        .find(|link| {
            link.split(';')
                .skip(1)
                .any(|param| param.trim() == "rel=\"next\"")
        })
    else {
        return Ok(None);
    };
    let token = next
        .split(';')
        .next()
        .and_then(|url| url.trim().strip_prefix('<')?.strip_suffix('>'))
        .and_then(|url| url.split_once('?'))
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
    use herald_ports::USER_AGENT;

    use super::*;

    #[test]
    fn a_request_to_gitlab_carries_its_token_as_a_bearer() {
        let request = request(
            Method::Get,
            format!("{API}/projects/o%2Fr"),
            Secret::new("TOKEN", "t0ken-value"),
        );
        assert_eq!(
            request.to_string(),
            format!(
                "GET https://gitlab.com/api/v4/projects/o%2Fr\nUser-Agent: {USER_AGENT}\nAuthorization: Bearer «secret:TOKEN»"
            )
        );
    }

    #[test]
    fn the_next_page_is_the_page_token_its_link_names() {
        let link = "<https://gitlab.example/api/v4/projects/1/repository/tree?id=1&page_token=abc123&pagination=keyset&per_page=100>; rel=\"next\"";
        assert_eq!(next_page(Some(link)), Ok(Some("abc123".to_owned())));
        let among = format!("<https://gitlab.example/x?page=1>; rel=\"first\", {link}");
        assert_eq!(next_page(Some(&among)), Ok(Some("abc123".to_owned())));
        assert_eq!(
            next_page(Some(
                "<https://gitlab.example/x?page_token=a%2Fb~c.d-e_f>; rel=\"next\""
            )),
            Ok(Some("a%2Fb~c.d-e_f".to_owned()))
        );
    }

    #[test]
    fn no_next_link_is_the_last_page() {
        assert_eq!(next_page(None), Ok(None));
        assert_eq!(
            next_page(Some(
                "<https://gitlab.example/x?page_token=a>; rel=\"prev\""
            )),
            Ok(None)
        );
        assert_eq!(
            next_page(Some("<https://gitlab.example/x?page_token=a>")),
            Ok(None)
        );
    }

    #[test]
    fn a_next_link_with_no_page_token_herald_may_send_is_refused() {
        for link in [
            "<https://gitlab.example/x?page=2>; rel=\"next\"",
            "<https://gitlab.example/x>; rel=\"next\"",
            "https://gitlab.example/x?page_token=a; rel=\"next\"",
            "<https://gitlab.example/x?page_token=>; rel=\"next\"",
            "<https://gitlab.example/x?page_token=a#b>; rel=\"next\"",
            "<https://gitlab.example/x?page_token=a b>; rel=\"next\"",
        ] {
            assert_eq!(
                next_page(Some(link)),
                Err("GitLab's next page names no page_token herald may send on".to_owned()),
                "{link}"
            );
        }
    }
}
