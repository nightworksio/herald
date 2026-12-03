//! The viewer an authenticating proxy names, taken only from a request
//! the proxy itself sent.

use std::net::IpAddr;

/// Why a request names no viewer through the proxy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unproxied {
    /// The host names no address the request came from.
    Unplaced,
    /// It came from an address the config names no proxy at.
    Elsewhere,
    /// It carries no identity in the proxy's header.
    Anonymous,
}

impl Unproxied {
    /// Why, for the log.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::Unplaced => "the host names no address the request came from",
            Self::Elsewhere => "the request came from an address the config names no proxy at",
            Self::Anonymous => "the request carries no identity in the proxy's header",
        }
    }
}

/// The viewer `identity` names, where the request came from `peer`, an
/// address among `proxies`, and `identity` is not blank; an IPv4 address
/// written as IPv6 is read as IPv4.
///
/// # Errors
///
/// Where the request did not come from a proxy, or names no viewer.
pub fn proxied<'a>(
    peer: Option<IpAddr>,
    proxies: &[IpAddr],
    identity: Option<&'a str>,
) -> Result<&'a str, Unproxied> {
    let peer = peer.ok_or(Unproxied::Unplaced)?.to_canonical();
    if !proxies.iter().any(|proxy| proxy.to_canonical() == peer) {
        return Err(Unproxied::Elsewhere);
    }
    identity
        .map(str::trim)
        .filter(|identity| !identity.is_empty())
        .ok_or(Unproxied::Anonymous)
}
