use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use serde::{Deserialize, Deserializer};

use crate::forge::Api;
use herald_core::unreserved;
use lunarlight_http::base::graphql_endpoint;

pub(crate) const API: Api = Api {
    url: herald_wire::gitlab::API,
    page: "per_page",
    event: "GitLab's release event",
    repository: "GitLab's project",
    releases: "GitLab's releases",
    release: "GitLab's release",
    tags: "GitLab's tags",
    tag: "GitLab's tag",
    listing: "GitLab's projects",
    file: "GitLab's file",
    packages: "GitLab's packages",
    versions: "GitLab's package versions",
    listed_page: std::num::NonZeroUsize::new(100).unwrap(),
};

/// The suffix of the times in GitLab's webhooks, which are in UTC.
const UTC: &str = " UTC";

/// A time as GitLab writes it in a webhook, `2026-10-28 21:42:40 UTC`, or
/// as an RFC 3339 timestamp.
pub(crate) fn when<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Timestamp>, D::Error> {
    let Some(text) = Option::<String>::deserialize(deserializer)? else {
        return Ok(None);
    };
    let parsed = match text.strip_suffix(UTC) {
        Some(civil) => civil
            .parse::<DateTime>()
            .and_then(|civil| civil.to_zoned_datetime(TimeZone::UTC))
            .map(|zoned| zoned.timestamp()),
        None => text.parse::<Timestamp>(),
    };
    parsed.map(Some).map_err(serde::de::Error::custom)
}

/// The segment a GitLab serves its REST API under.
const VERSION: &str = "v4";

/// The GraphQL endpoint beside `api`, a GitLab REST API: `/api/graphql`
/// beside `/api/v4`, under any relative root the instance is served at.
pub(crate) fn graphql(api: &str) -> String {
    graphql_endpoint(api, VERSION)
}

/// What a project's or a group's access token bot's username holds.
const TOKEN_BOT: &str = "_bot_";
/// What a service's bot's username ends with.
const BOT_ENDS: [&str; 2] = ["-bot", "[bot]"];

/// Whether `username` is a bot's: a project's or a group's access
/// token bot, or one ending in `-bot` or `[bot]`.
pub(crate) fn bot(username: &str) -> bool {
    username.contains(TOKEN_BOT) || BOT_ENDS.iter().any(|end| username.ends_with(end))
}

/// The web root of the instance whose REST API is `api`: `api` without
/// its `/api/v4`.
pub(crate) fn web(api: &str) -> String {
    let api = api.trim_end_matches('/');
    api.strip_suffix("/api/v4").unwrap_or(api).to_owned()
}

/// The base URL of a project's API, named by its full path.
pub(crate) fn project(api: &str, path: &str) -> String {
    format!("{api}/projects/{}", unreserved(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graphql_endpoint_is_beside_the_rest_api_under_any_relative_root() {
        assert_eq!(graphql(API.url), "https://gitlab.com/api/graphql");
        assert_eq!(
            graphql("https://git.example/gitlab/api/v4/"),
            "https://git.example/gitlab/api/graphql"
        );
        assert_eq!(
            graphql("https://git.example/api"),
            "https://git.example/api/graphql"
        );
    }
}
