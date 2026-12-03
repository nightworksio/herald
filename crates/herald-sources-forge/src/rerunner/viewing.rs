//! A viewer of the status page signed in at GitHub or GitLab by its web
//! redirect: the authorize page asked with a state and a PKCE challenge,
//! and the code it sends back exchanged with the client secret and the
//! verifier; and whether they administer a repository, not where the forge
//! finds no such repository for them (ADR-0099 decision 6).

use herald_core::Permission;
use herald_core::status::NOT_FOUND;
use herald_kinds::{Authorizing, Exchanging, Granted, Unpolled, Viewer};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, OperatorToken};

use super::{ForgeRerunner, TokenAnswer, form};
use crate::Forge;

/// The grant a code the authorize page sent back is exchanged under.
const CODE_GRANT: &str = "authorization_code";

/// The one PKCE method herald asks with.
const S256: &str = "S256";

/// What a viewer's code is refused with where the forge named no token.
const UNTOKENED: &str = "the forge named no token for the code it sent back";

impl ForgeRerunner {
    /// The authorize page's path on the sign-in's web root.
    const fn authorizing(&self) -> &'static str {
        match self.forge {
            Forge::GitLab => "/oauth/authorize",
            Forge::GitHub | Forge::Forgejo => "/login/oauth/authorize",
        }
    }
}

impl Viewer for ForgeRerunner {
    fn host(&self) -> String {
        crate::forge::host_of(self.forge, &self.api)
    }

    fn api(&self) -> &str {
        &self.api
    }

    fn authorize(&self, asked: Authorizing<'_>) -> Result<String, Unpolled> {
        let sign_in = self.sign_in()?;
        let scope = sign_in.scopes.join(" ");
        let mut fields = vec![
            ("client_id", sign_in.client_id.as_str()),
            ("redirect_uri", asked.callback),
            ("state", asked.state),
            ("code_challenge", asked.challenge),
            ("code_challenge_method", S256),
        ];
        if !scope.is_empty() {
            fields.push(("scope", &scope));
        }
        if self.forge == Forge::GitLab {
            fields.push(("response_type", "code"));
        }
        Ok(format!(
            "{}{}?{}",
            sign_in.web,
            self.authorizing(),
            form(&fields)
        ))
    }

    fn exchanged<'a>(
        &'a self,
        web: &'a dyn DynHttp,
        exchanging: Exchanging<'a>,
    ) -> Boxed<'a, Result<OperatorToken, Unpolled>> {
        Box::pin(async move {
            let sign_in = self.sign_in()?;
            let body = form(&[
                ("client_id", &sign_in.client_id),
                ("client_secret", exchanging.secret.expose()),
                ("code", exchanging.code),
                ("redirect_uri", exchanging.callback),
                ("code_verifier", exchanging.verifier),
                ("grant_type", CODE_GRANT),
            ]);
            let request = Self::posted(sign_in, self.endpoints().1, body, true);
            let mut answer = Erased(web)
                .send(request)
                .await
                .map_err(Unpolled::unreachable)?;
            crate::limited::checked(self.forge, "a viewer's token", &answer)?;
            let read =
                herald_wire::read::<TokenAnswer>("a viewer's token", self.parse, &answer.body);
            answer.wipe();
            let answer = read.map_err(Unpolled::unreadable)?;
            match (answer.access_token, answer.error) {
                (Some(token), None) => Ok(OperatorToken::new(token)),
                (_, error) => Err(Unpolled::Unreadable(error.map_or_else(
                    || UNTOKENED.to_owned(),
                    |error| format!("{UNTOKENED}: {error}"),
                ))),
            }
        })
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
