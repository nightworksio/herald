use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    GITHUB_API_URL, Host, Job, Local, Opened, Opening, Permit, StoreConfig, StoreKind, When,
    api_checked, call, unopened,
};
use herald_ports::RecordOptions;
use herald_records::Branch;
use herald_wire::{api, forgejo};
use lunarlight_forge::{Forge, Limits, Token};
use lunarlight_http::Method;
use lunarlight_secret::Secret;

use crate::StoreOptions;

/// What every run keeping its records on a Forgejo branch is told.
const LISTED: &str = "Each kind of record is one directory on the branch, listed 100 records a request through Forgejo's Git Trees API, up to 100000 records a directory. A write racing another on the branch is tried again. Keep few records with the store's retention, or choose a database for many.";

/// The most bytes of a record it keeps: as many as the git-branch store's,
/// well within the 10 MiB of a file Forgejo answers where its instance's
/// `[api] DEFAULT_MAX_BLOB_SIZE` says nothing.
const MOST_RECORD: usize = 1_000_000;

/// A branch of a Forgejo repository, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgejoBranchKind {}

impl StoreKind for ForgejoBranchKind {
    const NAME: &str = "forgejo-branch";
    const DESCRIPTION: &str =
        "One file per record on a `herald-state` branch of a Forgejo repository.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "keep each record as a file on the branch, make the branch in an empty repository, and rewrite the records an earlier herald kept on it",
        platform_permission: &["`write:repository`"],
        why: "Forgejo's token scope page maps each route under /repos to `repository`, and a write to its write scope",
        documented: &["https://forgejo.org/docs/latest/user/authentication/token-scope/"],
        when: When::Always,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/repos/{}/{}/branches/*"),
            call(Method::Get, "/repos/{}/{}"),
            call(Method::Get, "/repos/{}/{}/git/trees/*"),
            call(Method::Get, "/repos/{}/{}/git/commits/*"),
            call(Method::Get, "/repos/{}/{}/contents/*"),
            call(Method::Post, "/repos/{}/{}/contents"),
            call(Method::Post, "/repos/{}/{}/contents/*"),
            call(Method::Put, "/repos/{}/{}/contents/*"),
            call(Method::Delete, "/repos/{}/{}/contents/*"),
        ],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{api=Codeberg's `https://codeberg.org/api/v1` where `repository` is given, else the run's own `GITHUB_API_URL`}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the token as `Authorization: token`, `Accept: application/json` and herald's `User-Agent`",
        "the repository's and the branch's names in the path",
        "each record, sealed with the store's key, and its path",
        "a random stamp of each write",
        "a commit message naming the record's path",
    ];

    type Options = StoreOptions;
}

impl StoreOptions {
    /// The repository these options name, the API it is reached at and the
    /// token, each where given and else the run's own, as `opening` gives
    /// them.
    async fn reached<'a>(
        &'a self,
        opening: &'a dyn Opening,
    ) -> Result<(Cow<'a, str>, Cow<'a, str>, Secret<String>), String> {
        let repository = opening.repository(self.repository.as_deref())?;
        let api = match (&self.api, &self.repository) {
            (Some(api), _) => Cow::Borrowed(api.as_str()),
            (None, Some(_)) => Cow::Borrowed(forgejo::API),
            (None, None) => opening.var(GITHUB_API_URL).ok_or_else(|| {
                format!("{GITHUB_API_URL} is not set; give the store's api, or run herald in the repository's Forgejo Actions")
            })?,
        };
        let token = opening
            .token(
                self.token.as_ref(),
                "the forgejo-branch store needs a token that may push",
            )
            .await?;
        Ok((repository, api, token))
    }
}

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        ForgejoBranchKind::NAME
    }

    fn checked(&self) -> Result<(), (&'static str, String)> {
        api_checked(self.api.as_deref(), "https://forge.example/api/v1")
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let (repository, base, token) = self.reached(opening.as_ref()).await?;
            let unopened = |error: &dyn fmt::Display| unopened(ForgejoBranchKind::NAME, error);
            let api = api::at(
                Forge::Forgejo,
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
        self.token
            .iter()
            .map(|named| named.secret.as_str())
            .collect()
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
                token: Some(secret("T")),
                api: api.map(ToOwned::to_owned),
                key: secret("K"),
            }
            .checked()
        };
        assert_eq!(at(None), Ok(()));
        assert_eq!(at(Some("https://forge.example/api/v1")), Ok(()));
        let (key, said) = at(Some("https://user:hunter2@forge.example")).unwrap_err();
        assert_eq!(key, "api");
        assert!(
            said.ends_with("such as https://forge.example/api/v1"),
            "{said}"
        );
        assert!(!said.contains("hunter2"), "{said}");
    }

    #[test]
    fn its_options_are_a_forgejo_branch_store() {
        let options = StoreOptions {
            repository: None,
            branch: None,
            token: Some(secret("T")),
            api: None,
            key: secret("K"),
        };
        assert_eq!(options.kind(), "forgejo-branch");
        assert_eq!(ForgejoBranchKind::NAME, "forgejo-branch");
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
