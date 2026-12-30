//! The requests GitHub's REST API takes, from GitHub's own API or a GitHub
//! Enterprise Server's.

use herald_core::Address;
use herald_core::itself::USER_AGENT;
use herald_ports::Asking as _;
use lunarlight_forge::{Forge, GITHUB_API, GITHUB_MEDIA, GITHUB_VERSION, is_server};
use lunarlight_http::base::graphql_endpoint;
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText};

/// GitHub's own API, where no GitHub Enterprise Server's is named.
pub const API: &str = GITHUB_API;

/// GitHub, as an error names it.
pub const GITHUB: &str = "GitHub";

/// The media type GitHub's REST API answers a file's raw bytes in.
pub const RAW: &str = "application/vnd.github.raw+json";

/// The segment a GitHub Enterprise Server serves its REST API under.
const VERSION: &str = "v3";

/// The base URL of the GitHub API at `given`, or of GitHub's own.
#[must_use]
pub fn api(given: Option<&str>) -> String {
    given.unwrap_or(API).trim_end_matches('/').to_owned()
}

/// The GraphQL endpoint beside the REST API at `api`: a GitHub Enterprise
/// Server's `https://ghe.example/api/v3` answers GraphQL at
/// `https://ghe.example/api/graphql`, and api.github.com and a GHE.com
/// tenant's `https://api.acme.ghe.com` at `/graphql`.
#[must_use]
pub fn graphql(api: &str) -> String {
    graphql_endpoint(api, VERSION)
}

/// The committer github.com signs the commits it makes through its own API
/// for, with its own key.
const WEB_FLOW: &str = "noreply@github.com";

/// The committer the GitHub behind the REST API at `api` signs the commits
/// it makes through that API for, where herald knows it unasked:
/// github.com's beside api.github.com; none beside a GitHub Enterprise
/// Server's or a GHE.com tenant's, whose own a merge queue's `signer` names.
#[must_use]
pub fn web_flow(api: &str) -> Option<&'static str> {
    (api.trim_end_matches('/') == API).then_some(WEB_FLOW)
}

/// Whether the REST API at `api` is a GitHub Enterprise Server's, and not
/// github.com's or a GHE.com tenant's, told by its origin alone.
#[must_use]
pub fn server(api: &str) -> bool {
    Address::parse(api).is_some_and(|address| is_server(Forge::GitHub, address.written()))
}

/// `request` with the headers GitHub's REST API asks for, identified as
/// herald's.
#[must_use]
pub fn headed(request: Request) -> Request {
    request
        .accepting(GITHUB_MEDIA)
        .header("X-GitHub-Api-Version", SecretText::plain(GITHUB_VERSION))
        .identified(USER_AGENT)
}

/// A request to GitHub's REST API at `url`, carrying `token`.
#[must_use]
pub fn request(method: Method, url: String, token: Secret<String>) -> Request {
    headed(Request::new(method, SecretText::plain(url))).bearing(token)
}

#[cfg(test)]
mod tests {
    use herald_core::itself::USER_AGENT;

    use super::*;

    #[test]
    fn graphql_is_asked_beside_each_kind_of_github_s_rest_api() {
        for (rest, graphql) in [
            ("https://api.github.com", "https://api.github.com/graphql"),
            (
                "https://api.acme.ghe.com/",
                "https://api.acme.ghe.com/graphql",
            ),
            (
                "https://ghe.example/api/v3",
                "https://ghe.example/api/graphql",
            ),
            (
                "https://ghe.example/api/v3/",
                "https://ghe.example/api/graphql",
            ),
        ] {
            assert_eq!(super::graphql(rest), graphql, "{rest}");
        }
    }

    #[test]
    fn github_com_alone_signs_for_a_committer_herald_knows_unasked() {
        for (rest, signer) in [
            ("https://api.github.com", Some("noreply@github.com")),
            ("https://api.github.com/", Some("noreply@github.com")),
            ("https://api.acme.ghe.com", None),
            ("https://ghe.example/api/v3", None),
        ] {
            assert_eq!(web_flow(rest), signer, "{rest}");
        }
    }

    #[test]
    fn a_server_is_told_by_its_api_s_origin() {
        for (rest, served) in [
            ("https://api.github.com", false),
            ("https://api.acme.ghe.com", false),
            ("https://ghe.example/api/v3", true),
            ("https://ghe.example/api/v3/", true),
            ("http://127.0.0.1:3000", true),
            ("https://g\u{ef}thub.example/api/v3", true),
            ("not a url", false),
        ] {
            assert_eq!(server(rest), served, "{rest}");
        }
    }

    #[test]
    fn the_api_is_the_one_given_or_github_s_own_without_a_trailing_slash() {
        assert_eq!(api(None), "https://api.github.com");
        assert_eq!(
            api(Some("https://ghe.example/api/v3/")),
            "https://ghe.example/api/v3"
        );
    }

    #[test]
    fn a_request_carries_github_s_headers_herald_s_agent_and_the_token() {
        let request = request(
            Method::Post,
            "https://api.github.com/repos/o/r".to_owned(),
            Secret::named("TOKEN", "hunter2"),
        );
        assert_eq!(
            request.to_string(),
            format!(
                "POST https://api.github.com/repos/o/r\nAccept: application/vnd.github+json\nX-GitHub-Api-Version: 2022-11-28\nUser-Agent: {USER_AGENT}\nAuthorization: Bearer [REDACTED:TOKEN]"
            )
        );
    }
}
