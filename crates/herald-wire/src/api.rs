//! A forge's API, as herald reaches it through Lunarlight's client
//! (ADR-0149).

use herald_core::Address;
use herald_core::itself::USER_AGENT;
use lunarlight_forge::{Api, Error, Forge, Limits, Token};
use lunarlight_secret::Secret;

use crate::PARSE_LIMIT;

/// `forge`'s API at `base`, asked as herald with `token` where there is one,
/// each answer read within `limits`.
///
/// # Errors
///
/// Where `base` is no address it can be asked at, or no header carries
/// `token`.
pub fn at(forge: Forge, base: &str, token: Option<Token>, limits: Limits) -> Result<Api, Error> {
    let asked = Api::at_allowing_http(forge, base)?
        .identified(USER_AGENT)
        .limits(limits);
    match token {
        Some(token) => asked.token(token),
        None => Ok(asked),
    }
}

/// `forge`'s API at `api`, as a client reaches it, each request carrying
/// `token` and each answer read as far as herald parses one.
///
/// # Errors
///
/// Where `api` is no address it can be asked at, or no header carries
/// `token`.
pub fn reached(forge: Forge, api: &str, token: &Secret<String>) -> Result<Api, Error> {
    let address = Address::parse(api);
    let base = address.as_ref().map_or(api, Address::written);
    let limits = Limits::new().answer(PARSE_LIMIT);
    at(forge, base, Some(Token::Access(token.clone())), limits)
}

#[cfg(test)]
mod tests {
    use herald_testing::ScriptedHttp;
    use lunarlight_forge::{Kind, run};

    use super::*;

    const API: &str = "http://forge.example/api/v1/";

    fn asked(token: Option<Token>) -> Result<String, Error> {
        let api = at(Forge::Forgejo, API, token, Limits::new().answer(7))?;
        assert_eq!(api.read_within().most_answer(), 7);
        let scripted = ScriptedHttp::new(Vec::new());
        let reading = api.repository("o/r")?.branch("b")?;
        pollster::block_on(run(reading, &scripted)).unwrap_err();
        Ok(scripted.requests()[0].to_string())
    }

    #[test]
    fn an_api_is_asked_as_herald_with_the_token_given_and_within_the_limits() {
        let named = Token::Access(Secret::named("TOKEN", "t0ken-value"));
        let carrying = asked(Some(named)).unwrap();
        assert!(
            carrying.starts_with("GET http://forge.example/api/v1/repos/o/r/branches/b\n"),
            "{carrying}"
        );
        assert!(
            carrying.contains(&format!("User-Agent: {USER_AGENT}")),
            "{carrying}"
        );
        assert!(
            carrying.contains("Authorization: token [REDACTED:TOKEN]"),
            "{carrying}"
        );
        let bare = asked(None).unwrap();
        assert!(!bare.contains("Authorization"), "{bare}");
    }

    #[test]
    fn an_address_that_is_none_and_a_token_no_header_carries_are_refused() {
        let refused = at(Forge::Forgejo, "not a url", None, Limits::new()).map(|_| ());
        assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
        let empty = Token::Access(Secret::named("TOKEN", ""));
        assert_eq!(asked(Some(empty)).unwrap_err().reason(), Kind::BadToken);
    }

    #[test]
    fn each_forge_s_api_is_reached_as_a_client_writes_it_and_read_as_far_as_herald_parses() {
        let token = Secret::named("TOKEN", "t0ken-value");
        for forge in [Forge::GitHub, Forge::GitLab, Forge::Forgejo] {
            let api = reached(forge, "HTTPS://g\u{ef}t.example/api/", &token).unwrap();
            assert_eq!(api.forge(), forge);
            assert_eq!(api.base(), "https://xn--gt-tja.example/api");
            assert_eq!(api.read_within().most_answer(), PARSE_LIMIT);
        }
        let refused = reached(Forge::GitLab, "not a url", &token).map(|_| ());
        assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
    }
}
