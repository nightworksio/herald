//! The role a person signed in at GitHub or GitLab holds on a repository,
//! read with their own token (ADR-0068, ADR-0099 decision 6).

use herald_core::Permission;
use herald_kinds::{Granted, Unpolled};
use herald_ports::{DynHttp, Erased, Http as _, OperatorToken, Response};
use serde::Deserialize;

use super::{Access, ForgeRerunner};
use crate::Forge;

/// What the role is read as where it cannot be.
const WHAT: &str = "the operator's role on the repository";

#[derive(Deserialize)]
struct GithubRepository {
    permissions: Option<crate::roles::GithubPermissions>,
}

#[derive(Deserialize, Default)]
struct GitlabPermissions {
    project_access: Option<Access>,
    group_access: Option<Access>,
}

#[derive(Deserialize)]
struct GitlabProject {
    #[serde(default)]
    permissions: GitlabPermissions,
}

impl ForgeRerunner {
    /// What the forge answers, asked through `api` with `token`, of
    /// `repository` and the role the token's holder holds on it.
    pub(super) async fn role_asked(
        &self,
        api: &dyn DynHttp,
        token: &OperatorToken,
        repository: &str,
    ) -> Result<Response, Unpolled> {
        let request = self.operators(self.base(repository)?, token);
        Erased(api)
            .send(request)
            .await
            .map_err(Unpolled::unreachable)
    }

    /// Whether the role `answer` names holds `least` or above.
    pub(super) fn role(&self, answer: &Response, least: Permission) -> Result<Granted, Unpolled> {
        crate::limited::checked(self.forge, WHAT, answer)?;
        if self.forge == Forge::GitLab {
            let project: GitlabProject =
                herald_wire::read(WHAT, self.parse, &answer.body).map_err(Unpolled::unreadable)?;
            let held = [
                project.permissions.project_access,
                project.permissions.group_access,
            ]
            .into_iter()
            .flatten()
            .map(|access| access.access_level)
            .max()
            .unwrap_or_default();
            let enough = crate::roles::gitlab_role(held).is_some_and(|role| role >= least);
            return Ok(if enough {
                Granted::Enough
            } else {
                Granted::Short(format!("access level {held}"))
            });
        }
        let repository: GithubRepository =
            herald_wire::read(WHAT, self.parse, &answer.body).map_err(Unpolled::unreadable)?;
        let Some(named) = repository.permissions.unwrap_or_default().role() else {
            return Ok(Granted::Short("read or none".to_owned()));
        };
        Ok(if named >= least {
            Granted::Enough
        } else {
            Granted::Short(named.name().to_owned())
        })
    }
}
