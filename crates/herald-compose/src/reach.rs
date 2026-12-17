use std::fmt;

use herald_core::under_domain;
use herald_ports::out_of_reach;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::Handshake;
use lunarlight_url::{Host, Url};

/// Why a handshake herald's sockets cannot send as it is written is
/// refused.
const URL_ALONE: &str =
    "herald's sockets send their URL alone, with no header or sub-protocol and held to no address";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin {
    scheme: String,
    host: String,
    port: Option<u16>,
}

impl Origin {
    fn of(url: &Url) -> Option<Self> {
        Some(Self {
            scheme: url.scheme().to_owned(),
            host: url.host_str().filter(|host| !host.is_empty())?.to_owned(),
            port: url.port_or_known_default(),
        })
    }
}

/// The origins one destination may reach: each HTTPS origin its config names,
/// and plain HTTP only on a loopback origin named explicitly (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach(Vec<Origin>);

/// A base URL a destination may not be given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReachError {
    /// The base is not an absolute URL with a host.
    NotAUrl {
        /// The base as given.
        base: String,
    },
    /// The base is neither HTTPS nor HTTP on a loopback host.
    NotHttps {
        /// The base as given.
        base: String,
    },
}

impl fmt::Display for ReachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAUrl { base } => write!(f, "{base} is not a URL with a host"),
            Self::NotHttps { base } => write!(
                f,
                "{base} is not HTTPS; plain HTTP is allowed only on a loopback host"
            ),
        }
    }
}

impl Reach {
    /// The origins of `bases`.
    ///
    /// # Errors
    ///
    /// The first base that is not a URL with a host, or that is plain HTTP on
    /// a host other than a loopback one.
    pub fn new<'a>(bases: impl IntoIterator<Item = &'a str>) -> Result<Self, ReachError> {
        bases
            .into_iter()
            .map(|base| {
                let parsed = Url::parse(base).ok();
                let Some((url, origin)) =
                    parsed.and_then(|url| Origin::of(&url).map(|origin| (url, origin)))
                else {
                    return Err(ReachError::NotAUrl {
                        base: base.to_owned(),
                    });
                };
                if url.scheme() == "https" || (url.scheme() == "http" && loopback(&url)) {
                    Ok(origin)
                } else {
                    Err(ReachError::NotHttps {
                        base: base.to_owned(),
                    })
                }
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Whether `url` is on one of the origins.
    #[must_use]
    pub fn allows(&self, url: &Url) -> bool {
        Origin::of(url).is_some_and(|origin| self.0.contains(&origin))
    }
}

/// What sockets may reach: `wss` under its domains alone, and plain `ws`
/// only on a loopback host (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketReach(Vec<String>);

impl SocketReach {
    /// Sockets reaching only hosts under `domains`.
    pub fn under<'a>(domains: impl IntoIterator<Item = &'a str>) -> Self {
        Self(domains.into_iter().map(ToOwned::to_owned).collect())
    }

    /// Whether `url` may be reached.
    #[must_use]
    pub fn allows(&self, url: &Url) -> bool {
        let Some(host) = url.host_str() else {
            return false;
        };
        match url.scheme() {
            "wss" => self.0.iter().any(|domain| under_domain(host, domain)),
            "ws" => loopback(url),
            _ => false,
        }
    }

    /// The URL `handshake` opens a socket to, where it may be reached and
    /// the handshake asks for nothing beside it.
    ///
    /// # Errors
    ///
    /// Where the handshake cannot be sent as it is written, as Lunarlight's
    /// handshake says or as [`URL_ALONE`] says, or its URL may not be
    /// reached, refused without its query, which can carry a ticket.
    pub fn admitted(&self, handshake: &Handshake) -> Result<Url, HttpError> {
        let url = handshake.url.expose();
        let place = unqueried(&url);
        let beside = handshake.headers.iter().next().is_some()
            || !handshake.protocols.is_empty()
            || handshake.addresses.is_some();
        if let Some(why) = handshake
            .unsendable()
            .or_else(|| beside.then(|| URL_ALONE.to_owned()))
        {
            return Err(HttpError::new(UnansweredKind::Unsendable, &place, why));
        }
        Url::parse(&url)
            .ok()
            .filter(|parsed| self.allows(parsed))
            .ok_or_else(|| out_of_reach(&place))
    }
}

/// `url` without its query, which can carry a ticket: where a socket's
/// error names it.
#[must_use]
pub fn unqueried(url: &str) -> SecretText {
    SecretText::plain(url.split('?').next().unwrap_or_default())
}

fn loopback(url: &Url) -> bool {
    url.host().is_some_and(|host| match host {
        Host::Domain(domain) => domain == "localhost",
        Host::Ipv4(address) => address.is_loopback(),
        Host::Ipv6(address) => address.is_loopback(),
        Host::Opaque(_) | Host::Empty => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn an_opaque_or_empty_host_is_no_loopback_host() {
        assert!(loopback(&url("http://localhost:9")));
        assert!(!loopback(&url("opaque://localhost/")));
        assert!(!loopback(&url("file:///x")));
    }

    #[test]
    fn https_and_loopback_http_bases_are_reachable_on_their_own_origins_only() {
        let reach = Reach::new([
            "https://discord.com/api/v10",
            "http://127.0.0.1:8080",
            "http://localhost:9",
            "http://[::1]:7",
        ])
        .unwrap();
        assert!(reach.allows(&url("https://discord.com/api/v10/channels/1/messages")));
        assert!(reach.allows(&url("https://discord.com:443/other")));
        assert!(reach.allows(&url("http://127.0.0.1:8080/x")));
        assert!(reach.allows(&url("http://localhost:9/")));
        assert!(reach.allows(&url("http://[::1]:7/")));
        assert!(!reach.allows(&url("http://discord.com/api/v10")));
        assert!(!reach.allows(&url("https://discord.com:8443/api")));
        assert!(!reach.allows(&url("https://discord.com.example.org/api")));
        assert!(!reach.allows(&url("https://discord.com@example.org/api")));
        assert!(!reach.allows(&url("http://127.0.0.1:8081/")));
        assert!(!reach.allows(&url("data:text/plain,discord.com")));
    }

    #[test]
    fn a_base_that_is_no_url_or_not_https_is_refused_by_name() {
        assert!(Reach::new(["https://discord.com"]).is_ok());
        assert_eq!(
            Reach::new(["not a url"])
                .map(|_| ())
                .unwrap_err()
                .to_string(),
            "not a url is not a URL with a host"
        );
        assert_eq!(
            Reach::new(["http://discord.com"])
                .map(|_| ())
                .unwrap_err()
                .to_string(),
            "http://discord.com is not HTTPS; plain HTTP is allowed only on a loopback host"
        );
    }

    fn allowed(text: &str) -> bool {
        SocketReach::under(["discord.gg", "slack.com"]).allows(&url(text))
    }

    #[test]
    fn only_secure_sockets_under_the_domains_and_plain_ones_on_loopback_are_allowed() {
        assert!(allowed("wss://gateway.discord.gg/?v=10"));
        assert!(allowed("wss://gateway-us-east1-b.discord.gg"));
        assert!(allowed("wss://discord.gg"));
        assert!(allowed("wss://wss-primary.slack.com/link/?ticket=1"));
        assert!(!allowed("wss://evildiscord.gg"));
        assert!(!allowed("wss://discord.gg.evil.example"));
        assert!(!allowed("ws://gateway.discord.gg"));
        assert!(!allowed("https://gateway.discord.gg"));
        assert!(allowed("ws://127.0.0.1:9000"));
        assert!(allowed("ws://[::1]:9000"));
        assert!(allowed("ws://localhost:9000"));
        assert!(!allowed("ws://10.0.0.1"));
        assert!(!allowed("wss://127.0.0.1"));
        assert!(!allowed("data:text/plain,discord.gg"));
    }

    fn handshake(url: &str) -> Handshake {
        Handshake::new(SecretText::plain(url))
    }

    #[test]
    fn a_socket_not_allowed_is_refused_without_its_query() {
        let reach = SocketReach::under(["discord.gg", "slack.com"]);
        assert_eq!(
            reach
                .admitted(&handshake("wss://evil.example/?ticket=secret"))
                .map_err(|error| error.to_string()),
            Err("wss://evil.example/ may not be reached: it is not a host this destination may reach".to_owned())
        );
        assert!(reach.admitted(&handshake("not a url")).is_err());
        assert_eq!(
            reach
                .admitted(&handshake("wss://gateway.discord.gg/?v=10"))
                .map(|url| url.expose_href().to_owned()),
            Ok("wss://gateway.discord.gg/?v=10".to_owned())
        );
    }

    #[test]
    fn a_handshake_that_asks_for_more_than_its_url_is_refused_without_its_query() {
        let reach = SocketReach::under(["discord.gg", "slack.com"]);
        let url = "wss://gateway.discord.gg/?ticket=secret";
        let unsendable = |handshake: Handshake| {
            reach
                .admitted(&handshake)
                .map_err(|error| (error.unanswered(), error.to_string()))
        };
        let refused = |why: &str| {
            Err((
                UnansweredKind::Unsendable,
                format!("wss://gateway.discord.gg/ cannot be sent as it is written: {why}"),
            ))
        };
        for asking in [
            handshake(url).header("x-token", "1"),
            handshake(url).protocol("v1"),
            Handshake {
                addresses: Some(Vec::new()),
                ..handshake(url)
            },
        ] {
            assert_eq!(unsendable(asking), refused(URL_ALONE));
        }
        assert_eq!(
            unsendable(handshake(url).protocol("not a token")),
            refused("its sub-protocols cannot be sent")
        );
    }

    #[test]
    fn plain_http_off_loopback_is_refused() {
        for base in [
            "http://discord.com",
            "http://10.0.0.1",
            "http://[fe80::1]",
            "ftp://127.0.0.1",
        ] {
            assert_eq!(
                Reach::new([base]),
                Err(ReachError::NotHttps {
                    base: base.to_owned()
                }),
                "{base}"
            );
        }
    }

    #[test]
    fn a_base_that_is_not_a_url_with_a_host_is_refused() {
        assert_eq!(
            Reach::new(["discord.com"]),
            Err(ReachError::NotAUrl {
                base: "discord.com".to_owned()
            })
        );
        for base in ["https:", "file:///etc/passwd", "data:text/plain,x"] {
            assert_eq!(
                Reach::new([base]),
                Err(ReachError::NotAUrl {
                    base: base.to_owned()
                }),
                "{base}"
            );
        }
    }

    #[test]
    fn each_error_reads_as_a_sentence() {
        assert_eq!(
            ReachError::NotAUrl {
                base: "x".to_owned()
            }
            .to_string(),
            "x is not a URL with a host"
        );
        assert_eq!(
            ReachError::NotHttps {
                base: "http://x".to_owned()
            }
            .to_string(),
            "http://x is not HTTPS; plain HTTP is allowed only on a loopback host"
        );
    }
}
