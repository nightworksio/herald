use std::net::IpAddr;

use url::{Host, Url};

/// Whether `url` may be reached on others' behalf: it is on `scheme`, names
/// no user, and its host is a name, or an address `admits` (ADR-0007).
#[must_use]
pub fn reachable(url: &Url, scheme: &str, admits: fn(IpAddr) -> bool) -> bool {
    url.scheme() == scheme
        && url.username().is_empty()
        && url.password().is_none()
        && match url.host() {
            Some(Host::Domain(_)) => true,
            Some(Host::Ipv4(address)) => admits(IpAddr::V4(address)),
            Some(Host::Ipv6(address)) => admits(IpAddr::V6(address)),
            None => false,
        }
}

/// Whether `address` is on the public internet: Lunarlight's egress rule
/// holds it to be outside every private, shared, special-use and reserved
/// range, judging an IPv6 address that carries an IPv4 one by the IPv4
/// address, and it is no IPv6 address in `::/96` (ADR-0007, ADR-0143).
#[must_use]
pub fn public(address: IpAddr) -> bool {
    let compatible =
        matches!(address, IpAddr::V6(address) if address.segments().starts_with(&[0; 6]));
    !compatible && !lunarlight_egress::outward::internal(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_on_the_public_internet_are_public() {
        for address in [
            "93.184.216.34",
            "1.1.1.1",
            "100.63.255.255",
            "100.128.0.1",
            "192.0.1.1",
            "198.17.0.1",
            "198.20.0.1",
            "2606:4700::1111",
            "::ffff:93.184.216.34",
            "::ffff:0:5db8:d822",
            "2001:200::1",
            "3fef::1",
            "64:ff9b::5db8:d822",
            "2002:5db8:d822::1",
        ] {
            assert!(public(address.parse().unwrap()), "{address}");
        }
        for address in [
            "0.0.0.0",
            "0.1.2.3",
            "127.0.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "255.255.255.255",
            "192.0.2.1",
            "224.0.0.1",
            "240.0.0.1",
            "100.64.0.1",
            "100.127.255.255",
            "192.0.0.8",
            "198.18.0.1",
            "198.19.255.255",
            "::",
            "::1",
            "::127.0.0.1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
            "2002:a00:1::1",
            "100::1",
            "2001::1",
            "2001:2::1",
            "2001:10::1",
            "2001:1ff::1",
            "::ffff:0:a00:1",
            "::ffff:0:7f00:1",
            "2001:db8::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "febf::1",
            "fec0::1",
            "3fff::1",
            "3ffe::1",
            "3fff:fff::1",
            "5f00::1",
            "100:1::1",
            "4000::1",
            "1fff::1",
            "c000::1",
            "feff::1",
            "64:ff9b:1::5db8:d822",
            "ff02::1",
        ] {
            assert!(!public(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn a_url_is_reachable_on_its_scheme_with_no_user_at_a_name_or_an_admitted_address() {
        let url = |text: &str| Url::parse(text).unwrap();
        for text in [
            "https://social.example/x",
            "https://1.1.1.1/",
            "https://[2606:4700::1111]/",
        ] {
            assert!(reachable(&url(text), "https", public), "{text}");
        }
        for text in [
            "http://social.example/x",
            "https://ana@social.example/",
            "https://:pw@social.example/",
            "https://10.0.0.1/",
            "https://[::1]/",
            "data:text/plain,x",
        ] {
            assert!(!reachable(&url(text), "https", public), "{text}");
        }
    }

    #[test]
    fn an_ipv4_compatible_address_is_not_public_whatever_it_carries() {
        for address in ["::93.184.216.34", "::1.1.1.1", "::192.88.99.10"] {
            let address: IpAddr = address.parse().unwrap();
            assert!(!public(address), "{address}");
        }
    }
}
