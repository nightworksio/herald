use std::fmt;
use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    Entry, GITHUB_TOKEN, Grant, Host, Job, JobPermission, Local, Opened, Opening, Permit,
    StoreConfig, StoreKind, When, api_checked, call, unopened,
};
use herald_ports::RecordOptions;
use herald_records::Branch;
use herald_wire::{api, github};
use lunarlight_forge::{Forge, Limits, Token};
use lunarlight_http::Method;

use crate::StoreOptions;

/// What one listing of a kind of record holds at most.
const LISTED: &str = "Each kind of record is one directory on the branch, listed in one answer of GitHub's Git Trees API, which GitHub cuts short past its own limit: a directory that outgrows it can no longer be listed. Keep few records with the store's retention, or choose a database for many.";

/// A branch of the repository, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitBranchKind {}

impl StoreKind for GitBranchKind {
    const NAME: &str = "git-branch";
    const DESCRIPTION: &str = "One file per record on a `herald-state` branch.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "keep each record as a file on the branch, make the branch where it is missing, and rewrite the records an earlier herald kept on it",
        platform_permission: &["Contents: write", "a classic token's `repo`"],
        why: "GitHub's contents, blobs, trees, commits and references boxes name Contents: write for each write; a workflow's GITHUB_TOKEN takes it from `permissions: contents: write`",
        documented: &[
            "https://docs.github.com/en/rest/repos/contents#create-or-update-file-contents--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/repos/contents#delete-a-file--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/blobs#create-a-blob--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/trees#create-a-tree--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/commits#create-a-commit--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/refs#create-a-reference--fine-grained-access-tokens",
            "https://docs.github.com/en/rest/git/refs#update-a-reference--fine-grained-access-tokens",
            "https://docs.github.com/en/graphql/guides/forming-calls-with-graphql#authenticating-with-graphql",
        ],
        when: When::Always,
        job: Job::Token(Grant::Entries(PUSHES)),
        calls: &[
            call(Method::Get, "/repos/{}/{}/branches/*"),
            call(Method::Get, "/repos/{}/{}/contents/*"),
            call(Method::Put, "/repos/{}/{}/contents/*"),
            call(Method::Delete, "/repos/{}/{}/contents/*"),
            call(Method::Get, "/repos/{}/{}/git/trees/*"),
            call(Method::Post, "/repos/{}/{}/git/trees"),
            call(Method::Get, "/repos/{}/{}/git/blobs/*"),
            call(Method::Post, "/repos/{}/{}/git/blobs"),
            call(Method::Get, "/repos/{}/{}/git/commits/*"),
            call(Method::Post, "/repos/{}/{}/git/commits"),
            call(Method::Post, "/repos/{}/{}/git/refs"),
            call(Method::Patch, "/repos/{}/{}/git/refs/*"),
            call(Method::Post, "/graphql"),
            call(Method::Post, "/api/graphql"),
        ],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{api=https://api.github.com}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the token as `Authorization: Bearer`, GitHub's `Accept` and API version headers, and herald's `User-Agent`",
        "the repository's name in the path",
        "each record, sealed with the store's key, and its path",
        "a random stamp of each write",
        "a commit message naming the record's path",
    ];

    type Options = StoreOptions;
}

/// The most bytes of a file GitHub's Contents API answers as JSON: 1 MB.
const MOST_RECORD: usize = 1_000_000;

/// What a job's own token needs to push the branch.
const PUSHES: &[Entry] = &[Entry::write(JobPermission::Contents)];

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        GitBranchKind::NAME
    }

    fn checked(&self) -> Result<(), (&'static str, String)> {
        api_checked(self.api.as_deref(), "https://ghe.example/api/v3")
    }

    fn key(&self) -> Option<&SecretRef> {
        Some(&self.key)
    }

    fn most_record(&self) -> Option<usize> {
        Some(MOST_RECORD)
    }

    fn named(&self) -> Vec<&str> {
        self.token
            .iter()
            .map(|named| named.secret.as_str())
            .collect()
    }

    fn note(&self) -> Option<&'static str> {
        Some(LISTED)
    }

    fn job(&self) -> &'static [Entry] {
        let token = self
            .token
            .as_ref()
            .map_or(GITHUB_TOKEN, |token| token.secret.as_str());
        if token == GITHUB_TOKEN { PUSHES } else { &[] }
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let repository = opening.repository(self.repository.as_deref())?;
            let token = opening
                .token(
                    self.token.as_ref(),
                    "the git-branch store needs a token that may push",
                )
                .await?;
            let base = github::api(self.api.as_deref());
            let unopened = |error: &dyn fmt::Display| unopened(GitBranchKind::NAME, error);
            let api = api::at(
                Forge::GitHub,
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
        assert_eq!(at(Some("https://ghe.example/api/v3")), Ok(()));
        let (key, said) = at(Some("https://user:hunter2@forge.example")).unwrap_err();
        assert_eq!(key, "api");
        assert!(
            said.ends_with("such as https://ghe.example/api/v3"),
            "{said}"
        );
        assert!(!said.contains("hunter2"), "{said}");
    }

    #[test]
    fn its_options_are_a_git_branch_store() {
        let options = StoreOptions {
            repository: None,
            branch: None,
            token: Some(secret("T")),
            api: None,
            key: secret("K"),
        };
        assert_eq!(options.kind(), "git-branch");
        assert_eq!(GitBranchKind::NAME, "git-branch");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), vec!["T"]);
        assert_eq!(options.note(), Some(LISTED));
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
        assert_eq!(options.job(), &[] as &[Entry]);
    }

    #[test]
    fn the_job_s_own_token_keeps_its_records_with_contents_write() {
        let write = [Entry::write(JobPermission::Contents)];
        let absent = StoreOptions {
            repository: None,
            branch: None,
            token: None,
            api: None,
            key: secret("K"),
        };
        assert_eq!(absent.job(), write);
        let named = StoreOptions {
            token: Some(secret(GITHUB_TOKEN)),
            ..absent
        };
        assert_eq!(named.job(), write);
    }
}
