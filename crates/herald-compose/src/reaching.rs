//! What each connection the host's `fetch` makes may reach, and what of
//! its answer is read.

use crate::public::{public, reachable};
use crate::reach::Reach;
use herald_ports::{Base, Outbound, out_of_reach};
use lunarlight_egress::{Outward, Policy};
use lunarlight_http::HttpError;
use lunarlight_secret::SecretText;
use lunarlight_url::Url;

pub use herald_flows::EGRESS_GUARDED;
use herald_flows::egress_guarded;

/// What one connection may reach: the origins of its base, or any public
/// HTTPS origin, on others' behalf (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reaching {
    /// The origins of a base.
    Base(Reach),
    /// Any public HTTPS origin.
    Public,
    /// Nothing, on a host that may not fetch on others' behalf.
    Nothing,
}

impl Reaching {
    /// What a connection to `base` may reach.
    ///
    /// # Errors
    ///
    /// Where `base` is not a URL a connection may be bound to, saying why.
    pub fn of(base: Base<'_>) -> Result<Self, String> {
        match base {
            Base::At(url) => Reach::new([url])
                .map(Self::Base)
                .map_err(|error| error.to_string()),
            Base::Among(urls) => Reach::new(urls.iter().map(String::as_str))
                .map(Self::Base)
                .map_err(|error| error.to_string()),
            Base::Public => Ok(Self::Public),
        }
    }

    /// What a connection to `base` may reach on a host that resolves names
    /// out of herald's sight: nothing on others' behalf, as any name may
    /// resolve to a private address, unless `guarded` is [`EGRESS_GUARDED`]'s
    /// `true`.
    ///
    /// # Errors
    ///
    /// Where `base` is not a URL a connection may be bound to, saying why.
    pub fn unresolved(base: Base<'_>, guarded: Option<&str>) -> Result<Self, String> {
        Self::of(base).map(|reaching| match reaching {
            Self::Public if !egress_guarded(guarded) => Self::Nothing,
            reaching => reaching,
        })
    }

    /// Whether the connection reaches on others' behalf.
    #[must_use]
    pub fn public(&self) -> bool {
        *self == Self::Public
    }

    /// The egress policy a connection reaching this is held to within
    /// `outbound`: a base's, as `outbound` says, and one on others' behalf
    /// within ADR-0007's bounds, out on the internet as far as `public`
    /// says the host can tell.
    #[must_use]
    pub fn policy(&self, outbound: &Outbound, public: Outward) -> Policy {
        match self {
            Self::Public => Policy {
                outward: public,
                ..outbound.public().policy()
            },
            Self::Base(_) | Self::Nothing => outbound.policy(),
        }
    }

    /// The URL `request` names, where it may be reached.
    ///
    /// # Errors
    ///
    /// Where it may not, refused unsent.
    pub fn admitted(&self, url: &SecretText) -> Result<Url, HttpError> {
        Url::parse(&url.expose())
            .ok()
            .filter(|parsed| match self {
                Self::Base(reach) => reach.allows(parsed),
                Self::Public => reachable(parsed, "https", public),
                Self::Nothing => false,
            })
            .ok_or_else(|| out_of_reach(url))
    }
}

/// Whether `text` is an address on the public internet, as a host that
/// resolves names itself checks each address a name resolves to.
#[must_use]
pub fn public_address(text: &str) -> bool {
    text.parse().is_ok_and(public)
}

/// The query a request asked with, where it asked with one.
#[must_use]
pub fn asked_query(query: Option<String>) -> Option<String> {
    query.filter(|query| !query.is_empty())
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn a_request_asks_with_a_query_only_where_it_has_one() {
        assert_eq!(
            asked_query(Some("page=2".to_owned())).as_deref(),
            Some("page=2")
        );
        assert_eq!(asked_query(Some(String::new())), None);
        assert_eq!(asked_query(None), None);
    }

    fn plain(url: &str) -> SecretText {
        SecretText::plain(url)
    }

    #[test]
    fn a_host_out_of_sight_of_names_fetches_on_others_behalf_only_where_guarded() {
        let name = plain("https://social.example/actor");
        for unguarded in [None, Some(""), Some("false"), Some("TRUE")] {
            let reaching = Reaching::unresolved(Base::Public, unguarded).unwrap();
            assert_eq!(reaching, Reaching::Nothing);
            assert!(!reaching.public());
            assert_eq!(reaching.admitted(&name), Err(out_of_reach(&name)));
        }
        let guarded = Reaching::unresolved(Base::Public, Some("true")).unwrap();
        assert_eq!(guarded, Reaching::Public);
        assert!(guarded.admitted(&name).is_ok());
    }

    #[test]
    fn a_host_out_of_sight_of_names_still_reaches_a_base() {
        let base = Base::At("https://discord.com/api/v10");
        assert_eq!(Reaching::unresolved(base, None), Reaching::of(base));
        assert!(Reaching::unresolved(Base::At("not a url"), None).is_err());
    }

    #[test]
    fn a_base_connection_reaches_its_own_origin_alone() {
        let reaching = Reaching::of(Base::At("https://discord.com/api/v10")).unwrap();
        assert!(!reaching.public());
        assert_eq!(
            reaching
                .admitted(&plain("https://discord.com/api/v10/users/@me"))
                .map(|url| url.expose_href().to_owned()),
            Ok("https://discord.com/api/v10/users/@me".to_owned())
        );
        assert_eq!(
            reaching
                .admitted(&plain("https://example.org/"))
                .map_err(|error| error.to_string()),
            Err("https://example.org/ may not be reached: it is not a host this destination may reach".to_owned())
        );
        assert_eq!(
            Reaching::of(Base::At("http://discord.com")),
            Err(
                "http://discord.com is not HTTPS; plain HTTP is allowed only on a loopback host"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_connection_among_bases_reaches_each_of_their_origins_alone() {
        let bases = [
            "https://repo.packagist.org".to_owned(),
            "https://packagist.org".to_owned(),
        ];
        let reaching = Reaching::of(Base::Among(&bases)).unwrap();
        for url in [
            "https://repo.packagist.org/p2/a/b.json",
            "https://packagist.org/packages/list.json",
        ] {
            assert_eq!(
                reaching
                    .admitted(&plain(url))
                    .map(|url| url.expose_href().to_owned()),
                Ok(url.to_owned())
            );
        }
        assert!(reaching.admitted(&plain("https://example.org/")).is_err());
        let plain_http = [
            "https://a.example".to_owned(),
            "http://b.example".to_owned(),
        ];
        assert_eq!(
            Reaching::of(Base::Among(&plain_http)),
            Err(
                "http://b.example is not HTTPS; plain HTTP is allowed only on a loopback host"
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_public_connection_reaches_public_https_origins_alone() {
        let reaching = Reaching::of(Base::Public).unwrap();
        assert!(reaching.public());
        assert!(
            reaching
                .admitted(&plain("https://social.example/users/ana"))
                .is_ok()
        );
        for refused in ["https://10.0.0.1/", "http://social.example/", "not a url"] {
            assert!(reaching.admitted(&plain(refused)).is_err(), "{refused}");
        }
    }

    #[test]
    fn a_base_is_reached_as_the_config_says_and_others_within_the_public_bounds() {
        let outbound = Outbound {
            connect: jiff::SignedDuration::from_secs(20),
            body: 1024,
            ..Outbound::STANDARD
        };
        for reaching in [
            Reaching::of(Base::At("https://discord.com/api")).unwrap(),
            Reaching::Nothing,
        ] {
            assert_eq!(reaching.policy(&outbound, Outward::Only), outbound.policy());
        }
        let public = Reaching::Public.policy(&outbound, Outward::NamesUnchecked);
        assert_eq!(
            public,
            Policy {
                outward: Outward::NamesUnchecked,
                ..outbound.public().policy()
            }
        );
        assert_eq!(public.connect.get(), std::time::Duration::from_secs(5));
    }

    #[test]
    fn only_a_public_address_is_public() {
        assert!(public_address("93.184.216.34"));
        assert!(public_address("2606:4700::1111"));
        assert!(!public_address("10.0.0.1"));
        assert!(!public_address("::1"));
        assert!(!public_address("social.example"));
    }
}
