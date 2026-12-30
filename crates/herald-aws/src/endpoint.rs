use lunarlight_aws::{Endpoint, is_region};

/// Why no request for `region` can be signed, where none can: a region is
/// named as `lunarlight_aws::is_region` reads one, as the signer takes it
/// (ADR-0143).
#[must_use]
pub fn region_refused(region: &str) -> Option<&'static str> {
    (!is_region(region)).then_some(
        "it is no AWS region; write it as AWS names it, in lower-case ASCII letters, digits and `-`, such as \"eu-west-1\"",
    )
}

/// What is said of a URL that is no base URL an AWS service is reached at.
pub const NO_BASE: &str = "it is not an http:// or https:// URL with a host and with no login, query or fragment; give the endpoint's base URL, such as \"http://localhost:8000\"";

/// Why `url` is no base URL an AWS service is reached at, where it is none,
/// as [`Endpoint::given`] reads one (ADR-0143).
#[must_use]
pub fn base_refused(url: &str) -> Option<&'static str> {
    Endpoint::given(url).is_err().then_some(NO_BASE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_is_refused_where_the_signer_refuses_it() {
        use lunarlight_aws::{Credentials, Signer};
        use lunarlight_secret::Secret;
        for region in [
            "eu-west-1",
            "us-gov-west-1",
            "EU-WEST-1",
            "a",
            "",
            "eu_west_1",
            "eu west",
            "x@evil.example/",
            "ü",
            "a.b",
        ] {
            let keys = Credentials::new(Secret::new("id"), Secret::new("key"));
            let signed = Signer::new(keys, region, "dynamodb").is_ok();
            assert_eq!(region_refused(region).is_none(), signed, "{region}");
        }
        assert_eq!(
            region_refused("eu_west_1"),
            Some(
                "it is no AWS region; write it as AWS names it, in lower-case ASCII letters, digits and `-`, such as \"eu-west-1\""
            )
        );
    }

    #[test]
    fn a_base_is_refused_unless_it_is_http_or_https_with_a_host() {
        for base in [
            "http://localhost:8000",
            "https://dynamodb.eu-west-1.amazonaws.com",
            "http://127.0.0.1:4566/aws/",
        ] {
            assert_eq!(base_refused(base), None, "{base}");
        }
        for base in [
            "localhost:8000",
            "ftp://h.example/",
            "",
            "https://",
            "https://user@h.example",
            "https://h.example/?q=1",
            "https://h.example/#top",
        ] {
            assert!(base_refused(base).is_some(), "{base}");
        }
    }
}
