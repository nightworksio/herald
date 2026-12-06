use std::sync::Arc;

use herald_core::{RecordKind, SecretRef};
use herald_kinds::{
    Host, Local, Offer, Opened, Opening, Permit, SECRET_URL, StoreConfig, StoreKind, When, call,
};
use herald_ports::{Method, RecordOptions};

use crate::{ActionsCache, StoreOptions};

/// The Actions cache's results service, as herald's Action hands it on.
pub const RESULTS: &str = "ACTIONS_RESULTS_URL";
/// The run's token for the Actions cache, as herald's Action hands it on.
pub const RUNTIME_TOKEN: &str = "ACTIONS_RUNTIME_TOKEN";

/// What the Actions cache keeps apart and drops (ADR-0005).
const SCOPED: &str = "The Actions cache keeps records apart for each ref a run is on, and drops what no run reads for a week: a release run on its tag does not see what a run on the default branch wrote. Run housekeeping and polling on one ref, or choose a store that keeps records across refs.";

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
        Some(SCOPED)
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
            let cache =
                ActionsCache::new(results, token, self.prefix.as_deref()).keeping(&self.keeps);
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
    }
}
