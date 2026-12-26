use std::sync::Arc;

use herald_core::SecretRef;
use herald_kinds::{
    GITHUB_TOKEN, Grant, Host, Job, Local, Opened, Opening, Permit, StoreApp, StoreConfig,
    StoreKind, When, api_checked, call,
};
use herald_ports::{Boxed, RecordOptions};
use herald_wire::github;
use lunarlight_http::Method;
use lunarlight_secret::Secret;

use crate::{LockLease, RepoVariables, StoreOptions, Writer};

/// What repository variables hold at most (ADR-0005).
const CROWDED: &str = "Each record is a repository variable: a repository holds at most 500, and a run is handed at most 256 KB of them, so many records can crowd out the repository's own variables.";
/// Why the job's own token keeps no records here (ADR-0002).
const UNWRITABLE: &str = "a workflow's GITHUB_TOKEN cannot write the repository's variables; give a token with the repository's Variables permission, or app, a GitHub App herald mints one for";
/// Why a store naming no credential, or both, is refused (ADR-0118).
const ONE_WRITER: &str =
    "the store writes with token or with app's minted tokens; give one of them";
/// Why a token is minted for the store.
const NEEDS_TOKEN: &str =
    "the repo-variables store needs a token with the repository's Variables permission";

/// The repository's variables, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoVariablesKind {}

impl StoreKind for RepoVariablesKind {
    const NAME: &str = "repo-variables";
    const DESCRIPTION: &str = "The repository's variables.";
    const PERMITS: &[Permit] = &[
        Permit {
            feature: "keep each record as a repository variable: list, read, create, update and delete them",
            platform_permission: &["Variables: write", "a classic token's `repo`"],
            why: "GitHub's repository variable boxes name Variables: write for each write, and a classic token's `repo` scope; no workflow's GITHUB_TOKEN can be given it",
            documented: &[
                "https://docs.github.com/en/rest/actions/variables#create-a-repository-variable--fine-grained-access-tokens",
                "https://docs.github.com/en/rest/actions/variables#update-a-repository-variable--fine-grained-access-tokens",
            ],
            when: When::Always,
            job: Job::Token(Grant::Cannot(UNWRITABLE)),
            calls: &[
                call(Method::Get, "/repos/{}/{}/actions/variables"),
                call(Method::Post, "/repos/{}/{}/actions/variables"),
                call(Method::Get, "/repos/{}/{}/actions/variables/{}"),
                call(Method::Patch, "/repos/{}/{}/actions/variables/{}"),
                call(Method::Delete, "/repos/{}/{}/actions/variables/{}"),
            ],
        },
        Permit {
            feature: "write as the GitHub App `app` names, with an installation token herald mints for the one repository and Variables: write alone, revoking one GitHub answers wider",
            platform_permission: &["the App's Variables: write"],
            why: "GitHub mints an installation token holding the repositories and permissions it is asked for, within the App's own (ADR-0118)",
            documented: &[
                "https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app",
            ],
            when: When::Set("app"),
            job: Job::Apart,
            calls: &[
                call(Method::Get, "/repos/{}/{}/installation"),
                call(Method::Post, "/app/installations/{}/access_tokens"),
                call(Method::Delete, "/installation/token"),
            ],
        },
    ];
    const HOSTS: &[Host] = &[Host {
        origin: "{api=https://api.github.com}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "the token, or the installation token minted as `app`, as `Authorization: Bearer`, GitHub's `Accept` and API version headers, and herald's `User-Agent`",
        "where `app` is set, a JSON Web Token signed with the App's private key, to mint the installation token",
        "the repository's name in the path",
        "each record, sealed with the store's key, and its path",
        "the store's lock, a variable of its own holding a value no other run takes it as",
    ];

    type Options = StoreOptions;
}

/// The most bytes GitHub keeps in one repository variable: 48 KB.
const MOST_RECORD: usize = 48_000;

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        RepoVariablesKind::NAME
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
            .map(|token| token.secret.as_str())
            .collect()
    }

    fn note(&self) -> Option<&'static str> {
        Some(CROWDED)
    }

    fn writes_with(&self) -> Option<String> {
        Some(match (&self.token, &self.app) {
            (Some(token), _) => format!(
                "The repo-variables store writes with the token in {}, which needs the repository's Variables permission.",
                token.secret
            ),
            (None, Some(app)) => format!(
                "The repo-variables store writes with installation tokens herald mints as the GitHub App {app}, each holding Variables: write on the repository alone."
            ),
            (None, None) => ONE_WRITER.to_owned(),
        })
    }

    fn app(&self) -> Option<StoreApp<'_>> {
        self.app.as_deref().map(|app| StoreApp {
            app,
            api: github::api(self.api.as_deref()),
        })
    }

    fn checked(&self) -> Result<(), (&'static str, String)> {
        api_checked(self.api.as_deref(), "https://ghe.example/api/v3")?;
        match (&self.token, &self.app) {
            (Some(_), None) | (None, Some(_)) => Ok(()),
            (Some(_), Some(_)) => Err(("app", ONE_WRITER.to_owned())),
            (None, None) => Err(("token", ONE_WRITER.to_owned())),
        }
    }

    fn withheld(&self) -> Option<(&'static str, &'static str)> {
        self.token
            .as_ref()
            .filter(|token| token.secret == GITHUB_TOKEN)
            .map(|_| ("token", UNWRITABLE))
    }

    fn loosened(&self) -> Vec<(&'static str, &'static str)> {
        let lease = (self.lock_lease > LockLease::DEFAULT).then_some((
            "lock_lease",
            "a lock a stopped run left holds the store for longer",
        ));
        let patience = self.lock_patience.loosened().then_some((
            "lock_patience",
            "an undated lock a stopped run left holds the store for longer",
        ));
        lease.into_iter().chain(patience).collect()
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let repository = opening.repository(self.repository.as_deref())?;
            let writer = if let (Some(app), None) = (&self.app, &self.token) {
                let minting = Arc::clone(&opening);
                let (app, repository) = (app.clone(), repository.clone().into_owned());
                Writer::Minted(Arc::new(
                    move || -> Boxed<'o, Result<Secret<String>, String>> {
                        let minting = Arc::clone(&minting);
                        let (app, repository) = (app.clone(), repository.clone());
                        Box::pin(async move { minting.variables_token(&app, &repository).await })
                    },
                ))
            } else {
                let token = self.token.as_ref().ok_or(ONE_WRITER)?;
                Writer::Token(opening.secret(token.secret.as_str(), NEEDS_TOKEN).await?)
            };
            let variables = RepoVariables::new(&repository, self.api.as_deref())
                .locked(self.lock_lease, self.lock_patience);
            let http = opening.connect(variables.api())?;
            Ok(Opened::Kept(Box::new(
                variables.store(http, opening.nonce(), writer).with(options),
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use herald_core::RecordKind;

    use super::*;
    use crate::LockPatience;

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    #[test]
    fn its_api_is_a_web_address_that_names_no_user() {
        let at = |api: Option<&str>| {
            StoreOptions {
                token: Some(secret("T")),
                app: None,
                repository: None,
                api: api.map(ToOwned::to_owned),
                key: secret("K"),
                lock_lease: LockLease::DEFAULT,
                lock_patience: LockPatience::DEFAULT,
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
    fn its_options_are_a_repo_variables_store() {
        let options = StoreOptions {
            token: Some(secret("T")),
            app: None,
            repository: None,
            api: None,
            key: secret("K"),
            lock_lease: LockLease::DEFAULT,
            lock_patience: LockPatience::DEFAULT,
        };
        assert_eq!(options.kind(), "repo-variables");
        assert_eq!(RepoVariablesKind::NAME, "repo-variables");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), vec!["T"]);
        assert_eq!(options.note(), Some(CROWDED));
        assert!(options.keeps(RecordKind::Notes));
        assert_eq!(options.kept_by(RecordKind::Notes), None);
        assert!(!options.reads_posts());
        assert_eq!(options.most_record(), Some(MOST_RECORD));
        assert_eq!(options.withheld(), None);
        assert_eq!(options.app(), None);
        assert_eq!(options.checked(), Ok(()));
        assert_eq!(
            options.writes_with().as_deref(),
            Some(
                "The repo-variables store writes with the token in T, which needs the repository's Variables permission."
            )
        );
        let job = StoreOptions {
            token: Some(secret("GITHUB_TOKEN")),
            ..options
        };
        assert_eq!(job.withheld(), Some(("token", UNWRITABLE)));
    }

    #[test]
    fn an_app_writes_in_place_of_a_token_and_one_of_them_is_given() {
        let options = StoreOptions {
            token: None,
            app: Some("variables".to_owned()),
            repository: None,
            api: Some("https://ghe.example/api/v3/".to_owned()),
            key: secret("K"),
            lock_lease: LockLease::DEFAULT,
            lock_patience: LockPatience::DEFAULT,
        };
        assert_eq!(options.checked(), Ok(()));
        assert_eq!(options.named(), Vec::<&str>::new());
        assert_eq!(options.withheld(), None);
        assert_eq!(
            options.app(),
            Some(StoreApp {
                app: "variables",
                api: "https://ghe.example/api/v3".to_owned(),
            })
        );
        assert_eq!(
            options.writes_with().as_deref(),
            Some(
                "The repo-variables store writes with installation tokens herald mints as the GitHub App variables, each holding Variables: write on the repository alone."
            )
        );
        let both = StoreOptions {
            token: Some(secret("T")),
            ..options.clone()
        };
        assert_eq!(both.checked(), Err(("app", ONE_WRITER.to_owned())));
        let neither = StoreOptions {
            app: None,
            ..options
        };
        assert_eq!(neither.checked(), Err(("token", ONE_WRITER.to_owned())));
        assert_eq!(neither.writes_with().as_deref(), Some(ONE_WRITER));
    }

    #[test]
    fn its_lock_names_each_setting_above_its_default() {
        let options = StoreOptions {
            token: Some(secret("T")),
            app: None,
            repository: None,
            api: None,
            key: secret("K"),
            lock_lease: LockLease::DEFAULT,
            lock_patience: LockPatience::DEFAULT,
        };
        assert_eq!(options.loosened(), vec![]);
        let loosened = StoreOptions {
            lock_lease: LockLease::MOST,
            lock_patience: LockPatience::MOST,
            ..options
        };
        assert_eq!(
            loosened.loosened(),
            vec![
                (
                    "lock_lease",
                    "a lock a stopped run left holds the store for longer"
                ),
                (
                    "lock_patience",
                    "an undated lock a stopped run left holds the store for longer"
                ),
            ]
        );
    }
}
