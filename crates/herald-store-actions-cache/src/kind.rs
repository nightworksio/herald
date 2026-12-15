use std::sync::Arc;

use herald_core::{RecordKind, SecretRef};
use herald_kinds::{
    Grant, Host, Job, Local, Offer, Opened, Opening, Permit, SECRET_URL, StoreConfig, StoreKind,
    When, call,
};
use herald_ports::RecordOptions;
use lunarlight_http::Method;

use crate::mode::{MODE, limited};
use crate::{ActionsCache, Saves, StoreOptions};

/// The Actions cache's results service, as herald's Action hands it on.
pub const RESULTS: &str = "ACTIONS_RESULTS_URL";
/// The run's token for the Actions cache, as herald's Action hands it on.
pub const RUNTIME_TOKEN: &str = "ACTIONS_RUNTIME_TOKEN";
/// The ref the run is on, as GitHub Actions sets it, such as
/// `refs/heads/main` or `refs/tags/v1.0.0`.
pub const REF: &str = "GITHUB_REF";
/// The repository's default branch, as herald's Action hands it on.
pub const DEFAULT_BRANCH: &str = "HERALD_DEFAULT_BRANCH";

/// What names a branch's ref.
const BRANCHES: &str = "refs/heads/";

/// What the Actions cache keeps apart and drops, where a run on the
/// default branch alone saves (ADR-0005).
const SCOPED: &str = "The Actions cache keeps what a run saves for runs on its ref, every run restoring what a run on the default branch saved, and drops what no run reads for a week: herald saves its records only from a run on the default branch, and a run on a tag, a pull request or another branch reads them and writes none. Announce a release from the default branch: the release's workflow dispatches herald's there.";

/// What the Actions cache keeps apart and drops, where a run on any ref
/// saves (ADR-0005).
const EACH_REF: &str = "The Actions cache keeps what a run saves for runs on its ref, every run restoring what a run on the default branch saved, and drops what no run reads for a week: with saves = \"each-ref\", a run on any ref saves.";

/// What `saves = "each-ref"` costs (ADR-0005).
const SPLIT: &str = "the records split per ref: what a run on a tag, a pull request or another branch saves is not seen by a run on the default branch, which announces again what that run announced";

/// Why a run on the ref `at`, in a repository whose default branch is
/// `default`, saves no generation where a run on the default branch alone
/// saves; none where it is on the default branch.
fn unsaved(at: Option<&str>, default: Option<&str>) -> Option<String> {
    match (at, default) {
        (Some(at), Some(default)) if at.strip_prefix(BRANCHES) == Some(default) => None,
        (Some(at), Some(default)) => Some(format!(
            "this run is on {at}, and the Actions cache keeps what it saves for runs on {at} alone, so herald saves its records only from a run on the default branch, {default}, whose generations every run restores; announce a release from {default}, as a release job dispatching herald's workflow there does (gh workflow run <workflow> --ref {default}), or give [store] saves = \"each-ref\" where every run reading these records is on {at}"
        )),
        (None, _) => Some(format!(
            "{REF} is not set, so the ref this run saves for is not known; herald's Action runs on GitHub Actions, which sets it"
        )),
        (Some(_), None) => Some(format!(
            "{DEFAULT_BRANCH} is not set, so the default branch is not known; herald's Action sets it"
        )),
    }
}

/// The GitHub Actions cache, as a kind of store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionsCacheKind {}

impl StoreKind for ActionsCacheKind {
    const NAME: &str = "actions-cache";
    const DESCRIPTION: &str = "Generations of the GitHub Actions cache.";
    const NEEDS: Offer = Offer::WorkflowCache;
    const PERMITS: &[Permit] = &[Permit {
        feature: "keep each generation of records as an entry of the Actions cache",
        platform_permission: &[],
        why: "the cache's results service takes the runner's own `ACTIONS_RUNTIME_TOKEN`, which herald's Action hands on",
        documented: &[],
        when: When::Always,
        job: Job::Itself(Grant::Entries(&[])),
        calls: &[
            call(
                Method::Post,
                "/twirp/github.actions.results.api.v1.CacheService/GetCacheEntryDownloadURL",
            ),
            call(
                Method::Post,
                "/twirp/github.actions.results.api.v1.CacheService/CreateCacheEntry",
            ),
            call(
                Method::Post,
                "/twirp/github.actions.results.api.v1.CacheService/FinalizeCacheEntryUpload",
            ),
            call(Method::Get, SECRET_URL),
            call(Method::Put, SECRET_URL),
        ],
    }];
    const HOSTS: &[Host] = &[
        Host {
            origin: "the results service the run's `ACTIONS_RESULTS_URL` names",
            when: When::Always,
        },
        Host {
            origin: "the HTTPS blob URL the results service answers for each generation",
            when: When::Always,
        },
    ];
    const CARRIES: &[&str] = &[
        "`ACTIONS_RUNTIME_TOKEN` as `Authorization: Bearer` and herald's `User-Agent`, to the results service alone",
        "each cache key, its `prefix` and a generation's number, and the cache's version",
        "each generation of records, sealed with the store's key, to the blob URL alone",
    ];

    type Options = StoreOptions;
}

impl StoreConfig for StoreOptions {
    fn kind(&self) -> &'static str {
        ActionsCacheKind::NAME
    }

    fn key(&self) -> Option<&SecretRef> {
        Some(&self.key)
    }

    fn keeps(&self, kind: RecordKind) -> bool {
        self.keeps.contains(&kind)
    }

    fn kept_by(&self, kind: RecordKind) -> Option<String> {
        Some(format!("add \"{}\" to its keeps", kind.name()))
    }

    fn note(&self) -> Option<&'static str> {
        Some(match self.saves {
            Saves::DefaultBranch => SCOPED,
            Saves::EachRef => EACH_REF,
        })
    }

    fn loosened(&self) -> Vec<(&'static str, &'static str)> {
        match self.saves {
            Saves::DefaultBranch => Vec::new(),
            Saves::EachRef => vec![("saves", SPLIT)],
        }
    }

    fn open<'s, 'o: 's>(
        &'s self,
        opening: Arc<dyn Opening + 'o>,
        options: RecordOptions,
    ) -> Local<'s, Result<Opened<'o>, String>> {
        Box::pin(async move {
            let results = opening
                .var(RESULTS)
                .ok_or_else(|| format!("{RESULTS} is not set; herald reads it from the CI run"))?;
            let token = opening
                .secret(
                    RUNTIME_TOKEN,
                    "the actions-cache store runs through herald's Action",
                )
                .await?;
            let refused = limited(opening.var(MODE).as_deref())?.or_else(|| match self.saves {
                Saves::DefaultBranch => unsaved(
                    opening.var(REF).as_deref(),
                    opening.var(DEFAULT_BRANCH).as_deref(),
                ),
                Saves::EachRef => None,
            });
            let cache = ActionsCache::new(&results, token, self.prefix.as_deref())
                .keeping(&self.keeps)
                .refusing(refused);
            let http = opening.connect(cache.results())?;
            let connecting = Arc::clone(&opening);
            Ok(Opened::Kept(Box::new(
                cache
                    .store(http, Box::new(move |base: &str| connecting.connect(base)))
                    .with(options),
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(name: &str) -> SecretRef {
        SecretRef {
            secret: name.to_owned(),
        }
    }

    #[test]
    fn its_options_are_a_actions_cache_store() {
        let options = StoreOptions {
            prefix: None,
            keeps: vec![RecordKind::Pins],
            key: secret("K"),
            saves: Saves::default(),
        };
        assert_eq!(options.kind(), "actions-cache");
        assert_eq!(ActionsCacheKind::NAME, "actions-cache");
        assert_eq!(options.key(), Some(&secret("K")));
        assert_eq!(options.named(), Vec::<&str>::new());
        assert_eq!(options.note(), Some(SCOPED));
        assert!(options.keeps(RecordKind::Pins));
        assert!(!options.keeps(RecordKind::Notes));
        assert_eq!(
            options.kept_by(RecordKind::Notes).as_deref(),
            Some("add \"notes\" to its keeps")
        );
        assert!(!options.reads_posts());
        assert_eq!(options.loosened(), vec![]);
        let each_ref = StoreOptions {
            saves: Saves::EachRef,
            ..options
        };
        assert_eq!(each_ref.note(), Some(EACH_REF));
        assert_eq!(each_ref.loosened(), vec![("saves", SPLIT)]);
    }

    #[test]
    fn a_run_saves_only_on_the_default_branch_and_says_why_it_does_not() {
        assert_eq!(unsaved(Some("refs/heads/main"), Some("main")), None);
        assert_eq!(
            unsaved(Some("refs/heads/release/1"), Some("release/1")),
            None
        );
        let tagged = unsaved(Some("refs/tags/v1.0.0"), Some("main")).unwrap();
        assert!(
            tagged.starts_with("this run is on refs/tags/v1.0.0, and the Actions cache keeps what it saves for runs on refs/tags/v1.0.0 alone"),
            "{tagged}"
        );
        assert!(
            tagged.contains("gh workflow run <workflow> --ref main"),
            "{tagged}"
        );
        for elsewhere in ["refs/heads/mainline", "refs/pull/7/merge", "main"] {
            assert!(
                unsaved(Some(elsewhere), Some("main")).is_some(),
                "{elsewhere}"
            );
        }
        assert_eq!(
            unsaved(None, Some("main")).as_deref(),
            Some(
                "GITHUB_REF is not set, so the ref this run saves for is not known; herald's Action runs on GitHub Actions, which sets it"
            )
        );
        assert_eq!(
            unsaved(Some("refs/heads/main"), None).as_deref(),
            Some(
                "HERALD_DEFAULT_BRANCH is not set, so the default branch is not known; herald's Action sets it"
            )
        );
    }
}
