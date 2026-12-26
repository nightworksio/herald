//! What a config or an event names that goes into a URL: a web address, and
//! the names a path is built from. Every URL is read as WHATWG reads it, as
//! the HTTP clients that reach it do.

use std::ops::RangeInclusive;

use lunarlight_http::{Base, Plain, percent};
use lunarlight_url::{Position, Url};

/// The schemes a web address is written with.
pub(crate) const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];

/// A URL that names a host, read as WHATWG reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address(Url);

impl Address {
    /// `text` read as a URL, where it is one and names a host.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Url::parse(text)
            .ok()
            .filter(|url| url.host_str().is_some_and(|host| !host.is_empty()))
            .map(Self)
    }

    /// Its scheme, in lowercase.
    #[must_use]
    pub fn scheme(&self) -> &str {
        self.0.scheme()
    }

    /// Its host: a domain in lowercase, an IPv4 address, or an IPv6 address
    /// in brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }

    /// Its port, or its scheme's where it names none.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.0.port_or_known_default()
    }

    /// Its host, and its port where that is not its scheme's: what a `Host`
    /// header carries.
    #[must_use]
    pub fn authority(&self) -> String {
        match self.0.port() {
            Some(port) => format!("{}:{port}", self.host()),
            None => self.host().to_owned(),
        }
    }

    /// Its scheme and authority.
    #[must_use]
    pub fn origin(&self) -> String {
        format!("{}://{}", self.scheme(), self.authority())
    }

    /// Its path and query: what a request line names.
    #[must_use]
    pub fn target(&self) -> &str {
        self.0
            .slice(Position::BeforePath..Position::AfterQuery)
            .unwrap_or_default()
    }

    /// Whether it names a user or a password before its host.
    #[must_use]
    pub fn names_a_user(&self) -> bool {
        self.0.userinfo().is_some()
    }

    /// Its path alone.
    #[must_use]
    pub fn path(&self) -> &str {
        self.0.path()
    }

    /// Each name and value of its query, decoded, in order.
    #[must_use]
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        self.query_parts()
            .into_iter()
            .map(|(name, value)| (form_decoded(name), form_decoded(value.unwrap_or_default())))
            .collect()
    }

    /// The user it names before its host, as written; empty where it
    /// names none.
    #[must_use]
    pub fn username(&self) -> &str {
        self.0
            .userinfo()
            .map(|login| login.expose_username())
            .unwrap_or_default()
    }

    /// The password it names before its host, as written, where it names
    /// one.
    #[must_use]
    pub fn password(&self) -> Option<&str> {
        self.0.userinfo().and_then(|login| login.expose_password())
    }

    /// Each name of its query and its value where it gives one, as
    /// written.
    #[must_use]
    pub fn query_parts(&self) -> Vec<(&str, Option<&str>)> {
        self.0
            .query()
            .into_iter()
            .flat_map(|query| query.split('&'))
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (pair, None),
            })
            .collect()
    }

    /// Its fragment, as written, where it has one.
    #[must_use]
    pub fn fragment(&self) -> Option<&str> {
        self.0.fragment()
    }

    /// It as WHATWG writes it.
    #[must_use]
    pub fn written(&self) -> &str {
        self.0.expose_href()
    }

    /// Whether it is `https`, names no user, and carries no query or
    /// fragment.
    #[must_use]
    pub fn bare_https(&self) -> bool {
        self.scheme() == "https"
            && !self.names_a_user()
            && self.0.query().is_none()
            && self.0.fragment().is_none()
    }
}

/// `text` as a form writes a name or a value, decoded: each `+` a space and
/// each escape the byte it names, read as UTF-8 with what is no UTF-8
/// replaced.
fn form_decoded(text: &str) -> String {
    String::from_utf8_lossy(&percent::decode(&text.replace('+', " "))).into_owned()
}

/// Whether `url` is a web address: `https://` or `http://`, in any case,
/// then a host.
#[must_use]
pub fn web_url(url: &str) -> bool {
    let written = WEB_SCHEMES.iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|written| written.eq_ignore_ascii_case(scheme))
            && url
                .get(scheme.len()..)
                .is_some_and(|rest| !rest.starts_with(['/', '\\', '?', '#']))
    });
    written && Address::parse(url).is_some()
}

/// Whether `url` is where a forge's REST API may be: a web address, its
/// scheme in lowercase, that names no user, no query and no fragment.
#[must_use]
pub fn api_url(url: &str) -> bool {
    WEB_SCHEMES.iter().any(|scheme| url.starts_with(scheme))
        && web_url(url)
        && Address::parse(url)
            .is_some_and(|address| Base::new(address.written(), Plain::Allowed).is_ok())
}

/// `url` as a refusal names it: quoted, or kept back where it holds an `@`, a
/// `?` or a `#`, beside which a password or a token may be written.
#[must_use]
pub fn quoted_url(url: &str) -> String {
    if url.contains(['@', '?', '#']) {
        "an address kept back, as it may hold a password or a token,".to_owned()
    } else {
        format!("\"{url}\"")
    }
}

/// Whether `text` is a domain alone: two or more labels of lowercase ASCII
/// letters, digits and inner `-`, with no scheme, port or path.
#[must_use]
pub fn domain(text: &str) -> bool {
    let labels: Vec<&str> = text.split('.').collect();
    labels.len() > 1
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}

/// Whether `host` is `domain` or a host under it.
#[must_use]
pub fn under_domain(host: &str, domain: &str) -> bool {
    host == domain
        || host
            .strip_suffix(domain)
            .is_some_and(|rest| rest.ends_with('.'))
}

/// Whether `url` is a `wss://` URL whose host lies under one of `domains`,
/// with no credentials before it.
#[must_use]
pub fn socket_under(url: &str, domains: &[&str]) -> bool {
    Address::parse(url).is_some_and(|address| {
        address.scheme() == "wss"
            && !address.names_a_user()
            && domains
                .iter()
                .any(|domain| under_domain(address.host(), domain))
    })
}

/// Whether `path` is as many names as `names` allows, joined by `/`, each of
/// ASCII letters, digits, `.`, `_` and `-` and none of them `.` or `..`, so
/// it names one path and nothing else in a URL.
#[must_use]
pub fn path_of_names(path: &str, names: RangeInclusive<usize>) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    names.contains(&parts.len())
        && parts.iter().all(|name| {
            !name.is_empty()
                && *name != "."
                && *name != ".."
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_web_url_has_a_web_scheme_and_a_host() {
        for url in [
            "https://forge.example/api/v1",
            "http://127.0.0.1:8787/github",
            "HTTPS://Forge.example/x",
        ] {
            assert!(web_url(url), "{url}");
        }
        for url in [
            "ftp://forge.example",
            "https://",
            "https:///x",
            "http://?q",
            "https://[/",
            "https://a b/",
            "https:forge.example",
            "https:\\\\forge.example",
            "https://\\forge.example",
            "forge.example",
        ] {
            assert!(!web_url(url), "{url}");
        }
    }

    #[test]
    fn a_refused_address_is_quoted_unless_it_may_hold_a_password_or_a_token() {
        for url in ["", "ghe", "ftp://ghe.example", "HTTPS://ghe.example/api/v3"] {
            assert_eq!(quoted_url(url), format!("\"{url}\""));
        }
        for url in [
            "https://user:hunter2@ghe.example",
            "https://user:hunter2/@ghe.example",
            "user:hunter2@ghe.example",
            "https://ghe.example?token=hunter2",
            "https://ghe.example#hunter2",
        ] {
            assert_eq!(
                quoted_url(url),
                "an address kept back, as it may hold a password or a token,"
            );
        }
    }

    #[test]
    fn a_forge_s_api_is_a_web_address_alone_its_scheme_in_lowercase() {
        for url in [
            "https://ghe.example/api/v3",
            "https://GHE.example:8443/api/v3/",
            "http://127.0.0.1:3000/api/v1",
            "http://forge.internal/api/v1",
            "https://g\u{ef}t.example/api/v4",
        ] {
            assert!(api_url(url), "{url}");
        }
        for url in [
            "HTTPS://ghe.example/api/v3",
            "Http://ghe.example/api/v3",
            "https://user@ghe.example/api/v3",
            "https://user:pw@ghe.example/api/v3",
            "https://ghe.example/api/v3?a=b",
            "https://ghe.example/api/v3#a",
            "https:///ghe.example",
            "ftp://ghe.example",
            "https://a b/",
            "ghe",
        ] {
            assert!(!api_url(url), "{url}");
        }
    }

    #[test]
    fn an_address_names_its_query_decoded_and_as_written_and_its_user_and_password_as_written() {
        let named =
            Address::parse("https://me:pw@feed.example/a.atom?token=a%20b&x&token=c").unwrap();
        assert_eq!(
            named.query_pairs(),
            [
                ("token".to_owned(), "a b".to_owned()),
                ("x".to_owned(), String::new()),
                ("token".to_owned(), "c".to_owned()),
            ]
        );
        assert_eq!(
            named.query_parts(),
            [("token", Some("a%20b")), ("x", None), ("token", Some("c"))]
        );
        assert_eq!(
            Address::parse("https://feed.example/#top%21")
                .unwrap()
                .fragment(),
            Some("top%21")
        );
        assert_eq!(named.fragment(), None);
        assert_eq!((named.username(), named.password()), ("me", Some("pw")));
        let user = Address::parse("https://m%40e@feed.example/").unwrap();
        assert_eq!((user.username(), user.password()), ("m%40e", None));
        let bare = Address::parse("https://feed.example/a.atom").unwrap();
        assert_eq!(bare.query_pairs(), []);
        assert_eq!(bare.query_parts(), Vec::<(&str, Option<&str>)>::new());
        assert_eq!((bare.username(), bare.password()), ("", None));
    }

    #[test]
    fn a_bare_https_address_names_no_user_query_or_fragment() {
        for (url, bare) in [
            ("https://issuer.example/_services/token", true),
            ("https://issuer.example", true),
            ("http://issuer.example", false),
            ("https://user@issuer.example", false),
            ("https://:secret@issuer.example", false),
            ("https://issuer.example/?q", false),
            ("https://issuer.example/#f", false),
        ] {
            assert_eq!(Address::parse(url).unwrap().bare_https(), bare, "{url}");
        }
        assert_eq!(
            Address::parse("https://ghes.example/_services/token?x")
                .unwrap()
                .path(),
            "/_services/token"
        );
    }

    #[test]
    fn an_address_is_written_as_whatwg_writes_it() {
        for (url, written) in [
            ("https://Docs.Example", "https://docs.example/"),
            (
                "https://docs.example/a b\\c\td",
                "https://docs.example/a%20b/cd",
            ),
            ("http://[::1]:80/x?y#z", "http://[::1]/x?y#z"),
        ] {
            assert_eq!(Address::parse(url).unwrap().written(), written, "{url}");
        }
    }

    #[test]
    fn an_address_is_read_as_an_http_client_reads_it() {
        let cases = [
            (
                "https://github.com/cli/cli",
                "github.com",
                "github.com",
                "/cli/cli",
            ),
            (
                "https://user:secret@Forge.Example:8443/o/r?x=1#f",
                "forge.example",
                "forge.example:8443",
                "/o/r?x=1",
            ),
            ("https://[::1]:8/", "[::1]", "[::1]:8", "/"),
            ("http://127.0.0.1:80", "127.0.0.1", "127.0.0.1", "/"),
            (
                "https://dynamodb.eu-west-1.amazonaws.com:443",
                "dynamodb.eu-west-1.amazonaws.com",
                "dynamodb.eu-west-1.amazonaws.com",
                "/",
            ),
            (
                "https://evil.com\\.slack.com/",
                "evil.com",
                "evil.com",
                "/.slack.com/",
            ),
        ];
        for (url, host, authority, target) in cases {
            let address = Address::parse(url).unwrap();
            assert_eq!(address.host(), host, "{url}");
            assert_eq!(address.authority(), authority, "{url}");
            assert_eq!(address.target(), target, "{url}");
        }
        let address = Address::parse("https://u@h.example:8443/").unwrap();
        assert_eq!(address.scheme(), "https");
        assert_eq!(address.port(), Some(8443));
        assert_eq!(address.origin(), "https://h.example:8443");
        assert!(address.names_a_user());
        assert!(
            Address::parse("https://:p@h.example/")
                .unwrap()
                .names_a_user()
        );
        let plain = Address::parse("http://h.example/").unwrap();
        assert_eq!(plain.port(), Some(80));
        assert_eq!(plain.origin(), "http://h.example");
        assert!(!plain.names_a_user());
        for none in [
            "",
            "crates.io/api/v1",
            "mailto:a@b.example",
            "https://[/",
            "data:text/plain,x",
        ] {
            assert_eq!(Address::parse(none), None, "{none}");
        }
    }

    #[test]
    fn a_path_of_names_holds_nothing_that_moves_it() {
        assert!(path_of_names("nightworksio/herald", 2..=2));
        assert!(path_of_names("group/sub.group/my_name-2", 2..=20));
        assert!(path_of_names("caddy", 1..=2));
        for path in [
            "nightworksio",
            "a/b/c",
            "a/../b",
            "a/.",
            "a//b",
            "a/b?x=1",
            "a/b#x",
            "a/b%2F",
            "a/ b",
        ] {
            assert!(!path_of_names(path, 2..=2), "{path}");
        }
    }

    #[test]
    fn a_domain_is_lowercase_labels_with_nothing_around_them() {
        for good in ["slack.com", "gateway.discord.gg", "a-1.example"] {
            assert!(domain(good), "{good}");
        }
        for bad in [
            "localhost",
            "Slack.com",
            "slack.com:443",
            "https://slack.com",
            "slack..com",
            "-a.com",
            "a-.com",
            "slack.com/",
        ] {
            assert!(!domain(bad), "{bad}");
        }
    }

    #[test]
    fn a_socket_lies_under_a_domain_only_by_its_host() {
        let domains = ["slack.com", "discord.gg"];
        for good in [
            "wss://wss-primary.slack.com/link?ticket=1",
            "wss://slack.com",
            "wss://Resume.Discord.gg:443/?v=10",
        ] {
            assert!(socket_under(good, &domains), "{good}");
        }
        for bad in [
            "ws://slack.com/",
            "https://slack.com/",
            "wss://evilslack.com/",
            "wss://slack.com.evil.example/",
            "wss://slack.com@evil.example/",
            "wss://evil.example/slack.com",
            "wss://evil.example/?slack.com",
            "wss://[::1]:443/",
            "wss://evil.com\\.slack.com/",
            "wss://evil.com\\@slack.com/",
            "wss://user:pass@slack.com/",
        ] {
            assert!(!socket_under(bad, &domains), "{bad}");
        }
    }
}
