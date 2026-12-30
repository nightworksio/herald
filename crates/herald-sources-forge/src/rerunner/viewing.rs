//! A viewer of the status page signed in at GitHub or GitLab: where the
//! forge signs them in, as Lunarlight's [`Provider`] asks it; and whether
//! they administer a repository, not where the forge finds no such
//! repository for them (ADR-0099 decision 6).

use herald_core::Permission;
use herald_core::status::NOT_FOUND;
use herald_kinds::{Granted, Unpolled, Viewer};
use herald_ports::{Boxed, OperatorToken};
use lunarlight_http::DynHttp;
use lunarlight_oauth::Client;
use lunarlight_oauth::vendors::forge::Instance;
use lunarlight_secret::Secret;
use lunarlight_signin::Provider;

use super::ForgeRerunner;

impl Viewer for ForgeRerunner {
    fn host(&self) -> String {
        crate::forge::host_of(self.forge, &self.api)
    }

    fn api(&self) -> &str {
        &self.api
    }

    fn provider(
        &self,
        callback: &str,
        secret: Option<Secret<String>>,
    ) -> Result<Provider, Unpolled> {
        let sign_in = self.sign_in()?;
        let forge = Instance::at(self.forge.into(), &sign_in.web).map_err(Unpolled::unreadable)?;
        let client = match secret {
            Some(secret) => Client::post(&sign_in.client_id, secret),
            None => Client::public(&sign_in.client_id),
        };
        let mut provider =
            Provider::new(client, &forge.authorize_url(), &forge.token_url(), callback);
        if let Some(device) = forge.device_authorization_url() {
            provider = provider.device(&device);
        }
        if !sign_in.scopes.is_empty() {
            provider = provider.scope(&sign_in.scopes.join(" "));
        }
        Ok(provider)
    }

    fn administers<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a OperatorToken,
        repository: &'a str,
    ) -> Boxed<'a, Result<bool, Unpolled>> {
        Box::pin(async move {
            let answer = self.role_asked(api, token, repository).await?;
            if answer.status == NOT_FOUND {
                return Ok(false);
            }
            Ok(self.role(&answer, Permission::Admin)? == Granted::Enough)
        })
    }
}
