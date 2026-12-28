use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    Host, Job, Local, Opened, Opening, Permit, StoreConfig, StoreKind, When, api_checked, call,
    unopened,
};
use herald_ports::RecordOptions;
use herald_records::Branch;
use herald_wire::api;
use herald_wire::gitlab::{self, CI_API_V4_URL, CI_PROJECT_PATH};
use lunarlight_forge::{Forge, Limits, Token};
use lunarlight_http::Method;
use lunarlight_secret::Secret;

use crate::StoreOptions;

/// What every run keeping its records on a GitLab branch is told.
const LISTED: &str = "Each record is a directory of its own on the branch, read with one request and written with three; each kind of record is one directory, listed 100 records a request, up to 100000 records a directory. A write racing another on the branch is tried again. GitLab.com's Free plan takes 100 API requests a minute; keep few records with the store's retention, or choose a database for many.";

/// The most bytes of a record it keeps: as many as the git-branch store's,
/// well within the 20 MB past which GitLab takes 3 commits each 30
/// seconds.
const MOST_RECORD: usize = 1_000_000;

/// A branch of a GitLab project, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitLabBranchKind {}

impl StoreKind for GitLabBranchKind {
    const NAME: &str = "gitlab-branch";
    const DESCRIPTION: &str =
        "One directory per record on a `herald-state` branch of a GitLab project.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "keep each record in a directory of its own on the branch, make the branch in an empty project, and rewrite the records an earlier herald kept on it",
        platform_permission: &["`api`, with the Developer role or above"],
        why: "GitLab's scope page gives `write_repository` Git-over-HTTP and the repository files API alone, and `api` the commits API; its permissions page lets the Developer role push to a branch that is not protected",
        documented: &[
            "https://docs.gitlab.com/security/tokens/access_token_scopes/",
            "https://docs.gitlab.com/api/commits/",
            "https://docs.gitlab.com/api/repository_files/",
            "https://docs.gitlab.com/user/permissions/",
        ],
        when: When::Always,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/projects/{}/repository/branches/{}"),
            call(Method::Get, "/projects/{}/repository/tree"),
            call(Method::Get, "/projects/{}/repository/files/{}"),
            call(Method::Post, "/projects/{}/repository/commits"),
            call(Method::Get, "/projects/{}"),
            call(Method::Post, "/api/graphql"),
        ],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{api=GitLab.com's `https://gitlab.com/api/v4` where `repository` is given, else the run's own `CI_API_V4_URL`}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the token as `Authorization: Bearer`, and herald's `User-Agent`",
        "the project's path and the branch's name in the path",
        "each record, sealed with the store's key, and its path",
        "a random stamp of each write",
        "a commit message naming the record's path",
    ];

    type Options = StoreOptions;
}

impl StoreOptions {
    /// The project these options name, the API it is reached at, each where
    /// given and else the run's own, and the token, as `opening` gives them.
    async fn reached<'a>(
        &'a self,
        opening: &'a dyn Opening,
    ) -> Result<(Cow<'a, str>, Cow<'a, str>, Secret<String>), String> {
        let repository = match &self.repository {
            Some(repository) => Cow::Borrowed(repository.as_str()),
            None => opening.var(CI_PROJECT_PATH).ok_or_else(|| {
                format!("{CI_PROJECT_PATH} is not set; name the store's repository, or run herald in the project's GitLab CI/CD")
            })?,
        };
        let api = match (&self.api, &self.repository) {
            (Some(api), _) => Cow::Borrowed(api.as_str()),
            (None, Some(_)) => Cow::Borrowed(gitlab::API),
            (None, None) => opening.var(CI_API_V4_URL).ok_or_else(|| {
                format!("{CI_API_V4_URL} is not set; give the store's api, or run herald in the project's GitLab CI/CD")
            })?,
        };
        let token = opening
            .secret(
                &self.token.secret,
                "the gitlab-branch store needs a token that may create commits through GitLab's API",
            )
            .await?;
        Ok((repository, api, token))
    }
}

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        GitLabBranchKind::NAME
    }

    fn checked(&self) -> Result<(), (&'static str, String)> {
        api_checked(self.api.as_deref(), "https://gitlab.example/api/v4")
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let (repository, base, token) = self.reached(opening.as_ref()).await?;
            let unopened = |error: &dyn fmt::Display| unopened(GitLabBranchKind::NAME, error);
            let api = api::at(
                Forge::GitLab,
                &base,
                Some(Token::Access(token)),
                Limits::new(),
            )
            .map_err(|error| unopened(&error))?;
            let http = opening.connect(api.base())?;
            let store = Branch::new(api, &repository, self.branch.as_deref())
                .map_err(|error| unopened(&error))?
                .opened(http, opening.random(), options)
                .await
                .map_err(|error| unopened(&error))?;
            Ok(Opened::Kept(Box::new(store)))
        })
    }

    fn note(&self) -> Option<&'static str> {
        Some(LISTED)
    }

    fn most_record(&self) -> Option<usize> {
        Some(MOST_RECORD)
    }

    fn key(&self) -> Option<&SecretRef> {
        Some(&self.key)
    }

    fn named(&self) -> Vec<&str> {
        vec![self.token.secret.as_str()]
    }
}

#[cfg(test)]
mod tests {
    use herald_core::RecordKind;

    use super::*;

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    #[test]
    fn its_api_is_a_web_address_that_names_no_user() {
        let at = |api: Option<&str>| {
            StoreOptions {
                repository: None,
                branch: None,
                token: secret("T"),
                api: api.map(ToOwned::to_owned),
                key: secret("K"),
            }
            .checked()
        };
        assert_eq!(at(None), Ok(()));
        assert_eq!(at(Some("https://gitlab.example/api/v4")), Ok(()));
        let (key, said) = at(Some("https://user:hunter2@forge.example")).unwrap_err();
        assert_eq!(key, "api");
        assert!(
            said.ends_with("such as https://gitlab.example/api/v4"),
            "{said}"
        );
        assert!(!said.contains("hunter2"), "{said}");
    }

    #[test]
    fn its_options_are_a_gitlab_branch_store() {
        let options = StoreOptions {
            repository: None,
            branch: None,
            token: secret("T"),
            api: None,
            key: secret("K"),
        };
        assert_eq!(options.kind(), "gitlab-branch");
        assert_eq!(GitLabBranchKind::NAME, "gitlab-branch");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), vec!["T"]);
        assert_eq!(options.note(), Some(LISTED));
        assert!(LISTED.contains(&Branch::MOST_LISTED.to_string()));
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
    }
}
