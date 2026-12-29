use std::fmt;
use std::net::IpAddr;

use herald_flows::Admission;
use lunarlight_moth::Peer;

/// What a request asked, as a host that has no request of the `http`
/// crate's read it.
#[derive(Clone, PartialEq, Eq)]
pub struct HostRequest {
    /// The method, in capitals.
    pub method: String,
    /// The path and its query.
    pub target: String,
    /// Each header, as its name and value.
    pub headers: Vec<(String, String)>,
    /// The raw body.
    pub body: Vec<u8>,
    /// The address it came from, where the host names it.
    pub peer: Option<IpAddr>,
    /// Whether its delivery is let through once, or again.
    pub admission: Admission,
}

impl fmt::Debug for HostRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let headers: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("HostRequest")
            .field("method", &self.method)
            .field(
                "path",
                &self
                    .target
                    .split_once('?')
                    .map_or(self.target.as_str(), |(path, _)| path),
            )
            .field("headers", &headers)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .finish_non_exhaustive()
    }
}

impl TryFrom<HostRequest> for http::Request<Vec<u8>> {
    type Error = http::Error;

    fn try_from(asked: HostRequest) -> Result<Self, http::Error> {
        let mut request = http::Request::builder()
            .method(asked.method.as_str())
            .uri(asked.target)
            .extension(asked.admission);
        for (name, value) in asked.headers {
            request = request.header(name, value);
        }
        if let Some(peer) = asked.peer {
            request = request.extension(Peer::new(peer));
        }
        request.body(asked.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> HostRequest {
        HostRequest {
            method: "POST".to_owned(),
            target: "/matrix/chat/transactions/1?access_token=hs-secret".to_owned(),
            headers: vec![("Authorization".to_owned(), "Bearer round-secret".to_owned())],
            body: b"{}".to_vec(),
            peer: Some(IpAddr::from([192, 0, 2, 7])),
            admission: Admission::Again,
        }
    }

    #[test]
    fn a_request_debugs_without_its_query_header_values_or_body() {
        assert_eq!(
            format!("{:?}", asked()),
            r#"HostRequest { method: "POST", path: "/matrix/chat/transactions/1", headers: ["Authorization"], body: 2 bytes, .. }"#
        );
    }

    #[test]
    fn a_request_is_the_http_crate_s_with_all_it_asked() {
        let request = http::Request::try_from(asked()).unwrap();
        assert_eq!(request.method(), "POST");
        assert_eq!(request.uri().path(), "/matrix/chat/transactions/1");
        assert_eq!(request.uri().query(), Some("access_token=hs-secret"));
        assert_eq!(request.headers()["authorization"], "Bearer round-secret");
        assert_eq!(request.body(), b"{}");
        let beside = request.extensions();
        assert_eq!(beside.get(), Some(&Admission::Again));
        assert_eq!(beside.get(), Some(&Peer::new(IpAddr::from([192, 0, 2, 7]))));
    }

    #[test]
    fn a_method_or_a_header_no_request_carries_is_refused() {
        let odd = |change: fn(&mut HostRequest)| {
            let mut asked = asked();
            change(&mut asked);
            http::Request::try_from(asked).is_err()
        };
        assert!(odd(|asked| asked.method = "GET IT".to_owned()));
        assert!(odd(|asked| asked.target = "/a b".to_owned()));
        assert!(odd(
            |asked| asked.headers = vec![("a b".to_owned(), String::new())]
        ));
    }
}
