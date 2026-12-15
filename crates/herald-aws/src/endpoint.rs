use herald_core::Address;
use lunarlight_aws::dns_suffix;

/// The base URL of `service`'s own endpoint in `region`, in the region's
/// partition.
#[must_use]
pub fn endpoint(service: &str, region: &str) -> String {
    format!("https://{service}.{region}.{}", dns_suffix(region))
}

/// Why no request for `region` can be signed, where none can: a region is
/// named with ASCII letters, digits and `-` alone, as a signature's scope
/// holds it and the signer takes it (ADR-0143).
#[must_use]
pub fn region_refused(region: &str) -> Option<&'static str> {
    let named = !region.is_empty()
        && region
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    (!named).then_some(
        "it is no AWS region; write it with ASCII letters, digits and `-` alone, such as \"eu-west-1\"",
    )
}

/// Why no request to the base URL `url` can be signed, where none can: the
/// signer takes a URL over `http://` or `https://` with a host (ADR-0143).
#[must_use]
pub fn base_refused(url: &str) -> Option<&'static str> {
    let based =
        Address::parse(url).is_some_and(|address| matches!(address.scheme(), "http" | "https"));
    (!based).then_some(
        "it is not an http:// or https:// URL with a host; give the endpoint's base URL, such as \"http://localhost:8000\"",
    )
}

/// Where a service is reached: the base URL its paths are added to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    url: String,
}

impl Endpoint {
    /// `service` in `region`, at the base URL `given` where one is, or at
    /// the region's own endpoint.
    #[must_use]
    pub fn new(service: &str, region: &str, given: Option<&str>) -> Self {
        let url = given.map_or_else(
            || endpoint(service, region),
            |given| given.trim_end_matches('/').to_owned(),
        );
        Self { url }
    }

    /// Its base URL.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The URL of `path` under it.
    #[must_use]
    pub fn at(&self, path: &str) -> String {
        format!("{}{path}", self.url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_s_own_endpoint_is_in_its_region_s_partition() {
        let cases = [
            ("eu-west-1", "https://lambda.eu-west-1.amazonaws.com"),
            (
                "us-gov-west-1",
                "https://lambda.us-gov-west-1.amazonaws.com",
            ),
            ("cn-north-1", "https://lambda.cn-north-1.amazonaws.com.cn"),
            ("us-iso-east-1", "https://lambda.us-iso-east-1.c2s.ic.gov"),
            (
                "us-isob-east-1",
                "https://lambda.us-isob-east-1.sc2s.sgov.gov",
            ),
            (
                "us-isof-south-1",
                "https://lambda.us-isof-south-1.csp.hci.ic.gov",
            ),
            (
                "eu-isoe-west-1",
                "https://lambda.eu-isoe-west-1.cloud.adc-e.uk",
            ),
            (
                "eusc-de-east-1",
                "https://lambda.eusc-de-east-1.amazonaws.eu",
            ),
        ];
        for (region, url) in cases {
            assert_eq!(endpoint("lambda", region), url, "{region}");
        }
    }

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
                "it is no AWS region; write it with ASCII letters, digits and `-` alone, such as \"eu-west-1\""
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
        for base in ["localhost:8000", "ftp://h.example/", "", "https://"] {
            assert!(base_refused(base).is_some(), "{base}");
        }
    }

    #[test]
    fn an_endpoint_is_the_region_s_own_where_none_is_given() {
        let own = Endpoint::new("dynamodb", "cn-north-1", None);
        assert_eq!(own.url(), "https://dynamodb.cn-north-1.amazonaws.com.cn");
        assert_eq!(own.at("/"), "https://dynamodb.cn-north-1.amazonaws.com.cn/");
    }

    #[test]
    fn a_given_endpoint_is_kept_as_written_without_its_last_slash() {
        let given = Endpoint::new("lambda", "eu-west-1", Some("http://localhost:4566/aws/"));
        assert_eq!(given.url(), "http://localhost:4566/aws");
        assert_eq!(given.at("/2015"), "http://localhost:4566/aws/2015");
        let bare = Endpoint::new("lambda", "eu-west-1", Some("https://Lambda.Example:443"));
        assert_eq!(bare.url(), "https://Lambda.Example:443");
    }
}
