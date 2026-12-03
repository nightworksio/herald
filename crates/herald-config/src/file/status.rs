use std::num::NonZeroUsize;

use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::apps::TokenHash;

/// `[status]`: the operator's status page on the server (ADR-0099).
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Status")]
pub(crate) struct StatusFile {
    /// Whether the server serves the status page at `/herald/status`, its
    /// JSON at `/herald/status.json` and its stylesheet at
    /// `/herald/status.css`, under `[server] base`: false where absent, so
    /// those paths are answered as no page.
    #[schemars(with = "Option<bool>")]
    pub(crate) serve: Option<Spanned<bool>>,
    /// Who may read the page: `"link"` where absent, a link `herald status
    /// --link` prints, signed under a key herald makes once and keeps in its
    /// store and lasting 15 minutes, `herald status --new-key` replacing the
    /// key and ending every link signed under the one it replaces; `"proxy"`,
    /// the viewer an authenticating proxy names in `proxy.header`, taken
    /// only from a request whose peer address `proxy.from` names; or
    /// `"sign-in"`, the forge's sign-in, showing rows only of repositories
    /// where the viewer holds `admin`. herald serves the page with `"link"`
    /// or `"proxy"`: a config serving it with `"sign-in"` does not load.
    #[schemars(with = "Option<AccessFile>")]
    pub(crate) access: Option<Spanned<AccessFile>>,
    /// The authenticating proxy, where `access` is `"proxy"`.
    pub(crate) proxy: Option<ProxyFile>,
    /// The SHA-256 of each token that reads the page's JSON, written
    /// `sha256:` and 64 lowercase hex digits, as `herald token status`
    /// prints it. Each is scoped to `status:read`: it reads
    /// `/herald/status.json` and nothing else, sent as
    /// `Authorization: Bearer <token>`. A token is rotated by adding the new
    /// one before the old one is removed. With none, the JSON is read by no
    /// one.
    #[serde(default)]
    #[schemars(with = "Vec<TokenHash>")]
    pub(crate) tokens: Vec<Spanned<String>>,
    /// How many entries the page and its JSON show, newest first: 200
    /// where absent, at most 2000.
    #[schemars(with = "Option<NonZeroUsize>", range(min = 1, max = 2000))]
    pub(crate) most: Option<Spanned<NonZeroUsize>>,
}

/// Who may read the status page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename = "StatusAccess", rename_all = "kebab-case")]
pub(crate) enum AccessFile {
    /// A signed link.
    #[default]
    Link,
    /// An authenticating proxy's identity header.
    Proxy,
    /// The forge's sign-in.
    SignIn,
}

/// `[status.proxy]`: the authenticating proxy in front of the server.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "StatusProxy")]
pub(crate) struct ProxyFile {
    /// The header the proxy names the signed-in viewer in, such as
    /// `"X-Forwarded-User"`, or `"X-Auth-Request-Email"` for oauth2-proxy.
    #[schemars(with = "String", example = "X-Forwarded-User")]
    pub(crate) header: Spanned<String>,
    /// The IP address of each proxy, such as `"10.0.0.2"` or `"::1"`; the
    /// header is read only from a request whose peer is one of them.
    #[schemars(with = "Vec<String>")]
    pub(crate) from: Vec<Spanned<String>>,
}
