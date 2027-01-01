//! A person signed in by the forge's device flow through Lunarlight's OAuth
//! client, the scopes GitLab says their token holds, and the token revoked
//! (ADR-0068, ADR-0109, ADR-0149).

use herald_core::itself::USER_AGENT;
use herald_core::status::TOO_MANY_REQUESTS;
use herald_kinds::{Device, ELSEWHERE, Polled, SignIn, Unpolled};
use herald_ports::{Answering as _, OperatorToken, signed};
use herald_wire::SourceError;
use jiff::SignedDuration;
use lunarlight_http::{DynHttp, Request};
use lunarlight_oauth::vendors::forge::{Instance, TokenInfo};
use lunarlight_oauth::{
    Client, Device as Coded, DeviceAuthorization, Error, Grant, Polling, Reason, Revocation,
};

use super::{DENIED, ENDED, EXPIRED, ForgeRerunner, Holds};
use crate::limited::limit_reached;

/// What the device flow's codes are read as where they cannot be.
const CODE: &str = "a device code";

/// What the sign-in's token is read as where it cannot be.
const TOKEN: &str = "a sign-in's token";

/// What the scopes of a person's token are read as where they cannot be.
const SCOPES: &str = "the scopes of the operator's token";

/// What a person's token revoked is read as where it was not.
const REVOKED: &str = "the operator's token revoked";

/// Why the forge did not do as it was asked for `what`: a rate limit said as
/// one, a refusal by its code or else its status, and any other failure as
/// Lunarlight says it.
fn refused(what: &'static str, error: &Error) -> Unpolled {
    if error.status() == Some(TOO_MANY_REQUESTS) {
        return Unpolled::RateLimited(limit_reached(what, error.retry_after().and_then(signed)));
    }
    Unpolled::unread(match (error.status(), error.code()) {
        (Some(status), None) => SourceError::Answered { what, status },
        _ => SourceError::Unreadable {
            what,
            reason: error.to_string(),
        },
    })
}

/// What was `answered` for `what`, its failure said as [`refused`] says it.
fn read<T>(what: &'static str, answered: Result<T, Error>) -> Result<T, Unpolled> {
    answered.map_err(|error| refused(what, &error))
}

/// `waited` as herald counts a wait.
fn counted(waited: std::time::Duration) -> SignedDuration {
    SignedDuration::try_from(waited).unwrap_or(SignedDuration::MAX)
}

impl ForgeRerunner {
    /// The sign-in, its forge as Lunarlight's OAuth client names one, and
    /// the client a person signs in through, which holds no secret.
    fn instance(&self) -> Result<(&SignIn, Instance, Client), Unpolled> {
        let sign_in = self.sign_in()?;
        let forge = Instance::at(self.forge.into(), &sign_in.web).map_err(Unpolled::unreadable)?;
        Ok((sign_in, forge, Client::public(&sign_in.client_id)))
    }

    /// The codes a person signs in with, asked for through `web`.
    pub(super) async fn coded(&self, web: &dyn DynHttp) -> Result<Device, Unpolled> {
        let (sign_in, forge, client) = self.instance()?;
        let mut asked = DeviceAuthorization::new()
            .within(self.parse)
            .identified(USER_AGENT);
        if !sign_in.scopes.is_empty() {
            asked = asked.scope(&sign_in.scopes.join(" "));
        }
        let url = forge.device_authorization_url().unwrap_or_default();
        let request = read(CODE, asked.request(&url, &client))?;
        let answer = web.answer(request).await.map_err(Unpolled::unreachable)?;
        let elsewhere = || Unpolled::Unreadable(ELSEWHERE.to_owned());
        let coded = Coded::read(answer).map_err(|error| match error.reason() {
            Reason::Url => elsewhere(),
            _ => refused(CODE, &error),
        })?;
        if !sign_in.serves(coded.verification_uri()) {
            return Err(elsewhere());
        }
        Ok(Device {
            user_code: coded.user_code().expose().clone(),
            verification: coded.verification_uri().to_owned(),
            device_code: coded.device_code().clone(),
            interval: counted(coded.interval()),
            expires: counted(coded.expires_in()),
        })
    }

    /// What one ask through `web` for the token of the person signing in
    /// with `device` found.
    pub(super) async fn waited(
        &self,
        web: &dyn DynHttp,
        device: &Device,
    ) -> Result<Polled, Unpolled> {
        let (_, forge, client) = self.instance()?;
        let asked = Grant::device_code(device.device_code.clone())
            .within(self.parse)
            .identified(USER_AGENT);
        let request = read(TOKEN, asked.request(&forge.token_url(), &client))?;
        let answer = web.answer(request).await.map_err(Unpolled::unreachable)?;
        let mut polling = Polling::every(device.interval.unsigned_abs());
        let before = polling.interval();
        let token = match polling.read(answer) {
            Ok(Some(token)) => token,
            Ok(None) if polling.interval() > before => return Ok(Polled::Slower),
            Ok(None) => return Ok(Polled::Pending),
            Err(error) => {
                return match (error.reason(), error.code()) {
                    (_, Some("expired_token")) => Ok(Polled::Ended(EXPIRED.to_owned())),
                    (_, Some("access_denied")) => Ok(Polled::Ended(DENIED.to_owned())),
                    (Reason::Tokenless, _) | (Reason::Refused, Some(_)) => {
                        Ok(Polled::Ended(ENDED.to_owned()))
                    }
                    _ => Err(refused(TOKEN, &error)),
                };
            }
        };
        let signed_in = OperatorToken::new(token.access_token().expose().clone());
        let expiring = token.expires_in().is_some_and(|lasts| !lasts.is_zero());
        if self.holds == Holds::Approves && !expiring {
            return Ok(Polled::Ended(self.unexpiring(web, &signed_in).await));
        }
        Ok(Polled::Signed(signed_in))
    }

    /// The scopes GitLab names for `token` on its token's page, asked
    /// through `web`.
    pub(super) async fn token_scopes(
        &self,
        web: &dyn DynHttp,
        token: &OperatorToken,
    ) -> Result<Vec<String>, Unpolled> {
        let (_, forge, _) = self.instance()?;
        let url = forge.token_info_url().unwrap_or_default();
        let request: Request = read(SCOPES, TokenInfo::request(&url, &token.sent()))?
            .identified(USER_AGENT)
            .at_most(self.parse);
        let answer = web.answer(request).await.map_err(Unpolled::unreachable)?;
        let info = read(SCOPES, TokenInfo::read(&answer))?;
        Ok(info.scopes().to_vec())
    }

    /// Whether `token` was revoked through `web`: only GitLab lets a client
    /// without a secret revoke one.
    pub(super) async fn taken_back(
        &self,
        web: &dyn DynHttp,
        token: &OperatorToken,
    ) -> Result<bool, Unpolled> {
        if self.forge != crate::Forge::GitLab {
            return Ok(false);
        }
        let (_, forge, client) = self.instance()?;
        let url = forge.revocation_url().unwrap_or_default();
        let asked = Revocation::new(token.sent())
            .within(self.parse)
            .identified(USER_AGENT);
        let request = read(REVOKED, asked.request(&url, &client))?;
        let answer = web.answer(request).await.map_err(Unpolled::unreachable)?;
        read(REVOKED, Revocation::read(answer))?;
        Ok(true)
    }
}
