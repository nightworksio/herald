//! The `herald.toml` a first run writes (ADR-0091 decision 5).

use std::collections::BTreeSet;

use herald_config::Preset;
use herald_core::Signal;
use herald_kinds::{Key, Lands, Written};
use herald_sources_forge::Forge;
use lunarlight_config::toml::Value;

use crate::edited::{listed, put, read, secret, table, text};

/// The line that names the schema the config is checked against.
pub(crate) const SCHEMA: &str =
    "#:schema https://raw.githubusercontent.com/nightworksio/herald/main/herald.schema.json";

/// The secret a records store is sealed with.
pub(crate) const STORE_KEY: &str = "HERALD_STORE_KEY";

/// The secret a Forgejo or GitLab branch store's token is named as where
/// none is given.
pub(crate) const STORE_TOKEN: &str = "HERALD_STORE_TOKEN";

/// Where the records are kept that say what was sent once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kept {
    /// In the destination's own posts.
    Markers,
    /// In the GitHub Actions cache, sealed with [`STORE_KEY`].
    ActionsCache,
    /// On the repository's `herald-state` branch, as the forge's own
    /// `kind` of store keeps it, sealed with [`STORE_KEY`], written with
    /// the token the secret names.
    Branch {
        /// The store's kind: `forgejo-branch` or `gitlab-branch`.
        kind: &'static str,
        /// The secret holding a token that may write to the branch.
        token: String,
    },
}

impl Kept {
    /// The store a first run picks on `forge` for a way in that reads its
    /// posts back where `reads_back` (ADR-0091 decision 4): the markers
    /// store; else GitHub's Actions cache, and Forgejo's and GitLab's
    /// branch.
    pub(crate) fn picked(forge: Forge, reads_back: bool) -> Self {
        let branch = |kind| Self::Branch {
            kind,
            token: STORE_TOKEN.to_owned(),
        };
        match (reads_back, forge) {
            (true, _) => Self::Markers,
            (false, Forge::GitHub) => Self::ActionsCache,
            (false, Forge::Forgejo) => branch("forgejo-branch"),
            (false, Forge::GitLab) => branch("gitlab-branch"),
        }
    }

    /// Its `kind`, as `[store]` writes it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Markers => "markers",
            Self::ActionsCache => "actions-cache",
            Self::Branch { kind, .. } => kind,
        }
    }

    /// The `[store]` table that keeps the records here.
    pub(crate) fn table(&self) -> Value {
        let mut store = vec![("kind", text(self.kind()))];
        if self.sealed() {
            store.push(("key", secret(STORE_KEY)));
        }
        if let Self::Branch { token, .. } = self {
            store.push(("token", secret(token)));
        }
        table(store)
    }

    /// Whether it is sealed with [`STORE_KEY`].
    pub(crate) const fn sealed(&self) -> bool {
        !matches!(self, Self::Markers)
    }
}

/// What a first run answered.
pub(crate) struct First<'a> {
    /// The forge the repository is on.
    pub(crate) forge: Forge,
    /// The repository's path there.
    pub(crate) repository: &'a str,
    /// The forge's API, where it is not the public instance's.
    pub(crate) api: Option<&'a str>,
    /// The destination's kind.
    pub(crate) kind: &'a str,
    /// The keys the kind's questions write.
    pub(crate) keys: &'a [Key],
    /// The presets it announces with.
    pub(crate) presets: &'a [&'static Preset],
    /// Where the records are kept.
    pub(crate) store: &'a Kept,
    /// The secret the source reads with, where the workflow's job gives
    /// one: `GITHUB_TOKEN` in a GitHub Actions workflow.
    pub(crate) token: Option<&'a str>,
}

impl First<'_> {
    /// The source's name: the repository's own, as a name herald takes.
    pub(crate) fn source(&self) -> String {
        named_after(self.repository)
    }

    /// The secrets the config names, each once, in order of name.
    pub(crate) fn secrets(&self) -> Vec<&str> {
        let destination = self.keys.iter().filter_map(|key| match &key.value {
            Written::Secret(name) => Some(name.as_str()),
            Written::Text(_) => None,
        });
        let token = match self.store {
            Kept::Branch { token, .. } => Some(token.as_str()),
            Kept::Markers | Kept::ActionsCache => None,
        };
        let key = self.store.sealed().then_some(STORE_KEY);
        destination
            .chain(token)
            .chain(key)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The config's text.
    ///
    /// # Errors
    ///
    /// Where a name the answers give cannot be written as a key.
    pub(crate) fn text(&self) -> Result<String, String> {
        let mut file = read("")?;
        put(&mut file, &["version"], &Value::Integer(1))?;
        put(&mut file, &["store"], &self.store.table())?;
        let mut destination = vec![("kind", text(self.kind))];
        let mut routed = Vec::new();
        for key in self.keys {
            let written = match &key.value {
                Written::Secret(name) => secret(name),
                Written::Text(written) => text(written),
            };
            match key.lands {
                Lands::Destination => destination.push((key.key, written)),
                Lands::Route => routed.push((key.key, written)),
            }
        }
        put(&mut file, &["destinations", self.kind], &table(destination))?;
        let source = self.source();
        let mut sourced = vec![
            ("kind", text(self.forge.kind())),
            ("repository", text(self.repository)),
        ];
        if let Some(api) = self.api {
            sourced.push(("api", text(api)));
        }
        if let Some(token) = self.token {
            sourced.push(("token", secret(token)));
        }
        let signals = self.signals();
        if !signals.is_empty() && signals != Signal::DEFAULT.map(Signal::name) {
            sourced.push(("signals", listed(signals)));
        }
        put(&mut file, &["sources", &source], &table(sourced))?;
        for preset in self.presets {
            let mut adopted = vec![
                ("use", text(preset.name)),
                ("destination", text(self.kind)),
                ("sources", listed([source.as_str()])),
            ];
            adopted.extend(routed.iter().cloned());
            put(&mut file, &["presets", table_name(preset)], &table(adopted))?;
        }
        Ok(format!("{SCHEMA}\n{}", file.text()))
    }

    /// The signals the source announces: for each kind a route of a
    /// preset takes, the first signal of that kind.
    fn signals(&self) -> Vec<&'static str> {
        let kinds = self
            .presets
            .iter()
            .filter_map(|preset| preset.tables.parse::<toml::Table>().ok())
            .filter_map(|tables| {
                tables
                    .get("routes")
                    .and_then(toml::Value::as_array)
                    .cloned()
            })
            .flatten()
            .filter_map(|route| route.get("kinds").and_then(toml::Value::as_array).cloned())
            .flatten()
            .filter_map(|kind| kind.as_str().map(ToOwned::to_owned))
            .collect::<Vec<_>>();
        let mut signals = kinds
            .iter()
            .filter_map(|kind| {
                Signal::ALL
                    .into_iter()
                    .find(|signal| signal.kind().as_str() == kind)
            })
            .collect::<Vec<_>>();
        signals.sort_unstable();
        signals.dedup();
        signals.into_iter().map(Signal::name).collect()
    }
}

/// The last segment of `path`, as a name herald takes: lowercase, each run
/// of other characters than letters and digits a `-`; `repository` where
/// none is left.
pub(crate) fn named_after(path: &str) -> String {
    let last = path.rsplit('/').next().unwrap_or_default();
    let named = last
        .to_ascii_lowercase()
        .split(|one: char| !one.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if named.is_empty() {
        "repository".to_owned()
    } else {
        named
    }
}

/// The `[presets.<name>]` table a shipped preset is adopted as: its name
/// without herald's prefix.
pub(crate) fn table_name(preset: &Preset) -> &'static str {
    preset
        .name
        .strip_prefix(herald_config::SHIPPED_PREFIX)
        .unwrap_or(preset.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_of(repository: &str) -> String {
        First {
            forge: Forge::GitLab,
            repository,
            api: None,
            kind: "slack",
            keys: &[],
            presets: &[],
            store: &Kept::Markers,
            token: None,
        }
        .source()
    }

    #[test]
    fn a_source_is_named_after_its_repository_as_a_name_herald_takes() {
        assert_eq!(source_of("group/sub/My_App.rs"), "my-app-rs");
        assert_eq!(source_of("owner/__"), "repository");
    }
}
