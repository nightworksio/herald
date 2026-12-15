use herald_ports::Asking as _;
use lunarlight_http::{Http, HttpError, Request, Response};

use crate::reaching::Reaching;

/// Any `Http`, sending only what one connection may (ADR-0007): a request
/// herald's connections do not send, or one to a URL its [`Reaching`] does
/// not admit, is refused unsent.
#[derive(Debug, Clone)]
pub struct Reached<H> {
    http: H,
    reaching: Reaching,
}

impl<H> Reached<H> {
    /// `http`, sending only what `reaching` admits.
    #[must_use]
    pub const fn new(http: H, reaching: Reaching) -> Self {
        Self { http, reaching }
    }
}

impl<H: Http> Http for Reached<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(unsent) = request.unsent() {
            return Err(unsent);
        }
        self.reaching.admitted(&request.url)?;
        self.http.send(request).await
    }
}

#[cfg(test)]
mod tests {
    use herald_ports::Base;
    use herald_testing::ScriptedHttp;
    use lunarlight_http::{Headers, Method, UnansweredKind};
    use lunarlight_secret::SecretText;

    use super::*;

    const ISSUES: &str = "https://api.github.com/repos/o/r/issues";

    fn get(url: &str) -> Request {
        Request::new(Method::Get, SecretText::plain(url))
    }

    fn reached(answers: Vec<Response>) -> Reached<ScriptedHttp> {
        Reached::new(
            ScriptedHttp::new(answers),
            Reaching::of(Base::At("https://api.github.com")).unwrap(),
        )
    }

    #[test]
    fn a_request_it_admits_is_sent_and_answered() {
        let http = reached(vec![Response::new(200, Headers::new(), "[]")]);
        let answered = pollster::block_on(http.send(get(ISSUES))).unwrap();
        assert_eq!(answered.body.as_deref(), Some(&b"[]"[..]));
        assert_eq!(http.http.requests().len(), 1);
    }

    #[test]
    fn a_request_out_of_reach_or_unsendable_is_refused_unsent() {
        let http = reached(Vec::new());
        let away = pollster::block_on(http.send(get("https://example.org/"))).unwrap_err();
        assert_eq!(
            away.to_string(),
            "https://example.org/ may not be reached: it is not a host this destination may reach"
        );
        let broken = get(ISSUES).header("X-Note", SecretText::plain("a\nb"));
        let unsent = pollster::block_on(http.send(broken)).unwrap_err();
        assert_eq!(unsent.unanswered(), UnansweredKind::Unsendable);
        let held = Request {
            addresses: Some(vec![std::net::IpAddr::from([140, 82, 112, 5])]),
            ..get(ISSUES)
        };
        let addressed = pollster::block_on(http.send(held)).unwrap_err();
        assert_eq!(addressed.unanswered(), UnansweredKind::Unsendable);
        assert_eq!(http.http.requests(), Vec::new());
    }
}
