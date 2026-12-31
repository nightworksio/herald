/// A layer of the workspace, in the order in which layers may name each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// The domain, with no I/O.
    Core,
    /// The traits through which everything outside is reached.
    Ports,
    /// The fakes, the replaying `Http` and the conformance suites.
    Testing,
    /// What siblings of a later layer share: records kept one per path and
    /// the SQL the SQL stores run, the kinds' registry, keys' encodings,
    /// AWS signing, OAuth sign-ins, posts to a chat, the status page, what
    /// every source reads its answers with, and what instances say to each
    /// other.
    Kits,
    /// One crate per source family.
    Sources,
    /// One crate per destination.
    Destinations,
    /// One crate per store.
    Stores,
    /// `herald.toml` read into typed config.
    Config,
    /// The commands as flows over the ports.
    Flows,
    /// What every driver composes over a host's ports.
    Composition,
    /// herald as one application, over what the composition gives.
    Application,
    /// The ports implemented on the crates of the targets that compile them.
    Native,
    /// The HTTP endpoint the native drivers serve.
    Serving,
    /// The composition roots.
    Drivers,
    /// Development tooling, outside the order: it names no layer and no layer
    /// names it.
    Tooling,
}

impl Layer {
    /// The layer the workspace crate `name` belongs to, if any.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        match name {
            "herald-core" => Some(Self::Core),
            "herald-ports" => Some(Self::Ports),
            "herald-testing" => Some(Self::Testing),
            "herald-aws" | "herald-chat" | "herald-keys" | "herald-kinds" | "herald-models"
            | "herald-oauth" | "herald-pages" | "herald-peers" | "herald-pieces"
            | "herald-records" | "herald-wire" => Some(Self::Kits),
            "herald-config" => Some(Self::Config),
            "herald-flows" => Some(Self::Flows),
            "herald-compose" => Some(Self::Composition),
            "herald-app" => Some(Self::Application),
            "herald-crypto" | "herald-environment" | "herald-native" | "herald-spin" => {
                Some(Self::Native)
            }
            "herald-server" => Some(Self::Serving),
            "herald" | "herald-fastly" | "herald-pieces-writer" | "herald-wasi" | "herald-wasm" => {
                Some(Self::Drivers)
            }
            "herald-arch" | "herald-live" => Some(Self::Tooling),
            _ if name.starts_with("herald-sources-") => Some(Self::Sources),
            _ if name.starts_with("herald-dest-") => Some(Self::Destinations),
            _ if name.starts_with("herald-store-") => Some(Self::Stores),
            _ => None,
        }
    }

    /// Whether the layer may hold an async runtime and real I/O.
    #[must_use]
    pub fn does_io(self) -> bool {
        matches!(
            self,
            Self::Native | Self::Serving | Self::Drivers | Self::Tooling
        )
    }

    /// Whether the layer may name an outside crate directly.
    #[must_use]
    pub fn allows_outside(self, name: &str) -> bool {
        self.does_io() || outside_allowed(self).contains(&name)
    }
}

fn outside_allowed(layer: Layer) -> &'static [&'static str] {
    match layer {
        Layer::Core => CORE,
        Layer::Ports => PORTS,
        Layer::Flows => FLOWS,
        Layer::Composition => COMPOSITION,
        Layer::Application => APPLICATION,
        Layer::Testing => TESTING,
        Layer::Kits => KITS,
        Layer::Sources => SOURCES,
        Layer::Destinations => DESTINATIONS,
        Layer::Stores => STORES,
        Layer::Config => CONFIG,
        _ => &[],
    }
}

/// The outside crates the core layer may name.
const CORE: &[&str] = &[
    "jiff",
    "lunarlight-clock",
    "lunarlight-codeowners",
    "lunarlight-crypto",
    "lunarlight-csv",
    "lunarlight-glob",
    "lunarlight-http",
    "lunarlight-lines",
    "lunarlight-markdown",
    "lunarlight-said",
    "lunarlight-token",
    "lunarlight-units",
    "lunarlight-url",
    "lunarlight-version",
    "lunarlight-webhook",
    "lunarlight-xml",
    "minijinja",
    "regex",
    "schemars",
    "serde",
    "serde_json",
    "toml_datetime",
];

/// The outside crates the ports layer may name.
const PORTS: &[&str] = &[
    "jiff",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-egress",
    "lunarlight-http",
    "lunarlight-pace",
    "lunarlight-redact",
    "lunarlight-secret",
    "lunarlight-socket",
    "lunarlight-store",
    "zeroize",
];

/// The outside crates the flows layer may name.
const FLOWS: &[&str] = &[
    "futures-util",
    "http",
    "lunarlight-activitypub",
    "jiff",
    "lunarlight-ci",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-http",
    "lunarlight-json",
    "lunarlight-llm",
    "lunarlight-rand",
    "lunarlight-redact",
    "lunarlight-secret",
    "lunarlight-signature",
    "lunarlight-signin",
    "lunarlight-socket",
    "lunarlight-store",
    "lunarlight-webhook",
    "send_wrapper",
];

/// The outside crates the composition layer may name.
const COMPOSITION: &[&str] = &[
    "jiff",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-egress",
    "lunarlight-http",
    "lunarlight-llm",
    "lunarlight-markdown",
    "lunarlight-pace",
    "lunarlight-rand",
    "lunarlight-redact",
    "lunarlight-secret",
    "lunarlight-socket",
    "lunarlight-store",
    "lunarlight-url",
    "lunarlight-xml",
    "serde_json",
];

/// The outside crates the application layer may name.
const APPLICATION: &[&str] = &["http", "lunarlight-moth", "lunarlight-rand"];

/// The outside crates the testing layer may name.
const TESTING: &[&str] = &[
    "futures-util",
    "jiff",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-http",
    "lunarlight-rand",
    "lunarlight-secret",
    "lunarlight-socket",
    "lunarlight-store",
    "serde",
    "serde_json",
];

/// The outside crates the kits layer may name.
const KITS: &[&str] = &[
    "jiff",
    "lunarlight-activitypub",
    "lunarlight-aws",
    "lunarlight-chat",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-forge",
    "lunarlight-http",
    "lunarlight-json",
    "lunarlight-llm",
    "lunarlight-markdown",
    "lunarlight-oauth",
    "lunarlight-oci",
    "lunarlight-rand",
    "lunarlight-secret",
    "lunarlight-signature",
    "lunarlight-signin",
    "lunarlight-socket",
    "lunarlight-store",
    "lunarlight-store-forge",
    "lunarlight-version",
    "lunarlight-webhook",
    "lunarlight-xml",
    "lunarlight-yaml",
    "serde",
    "serde_json",
];

/// The outside crates the sources layer may name.
const SOURCES: &[&str] = &[
    "jiff",
    "lunarlight-ci",
    "lunarlight-codeowners",
    "lunarlight-crypto",
    "lunarlight-feed",
    "lunarlight-forge",
    "lunarlight-http",
    "lunarlight-markdown",
    "lunarlight-oauth",
    "lunarlight-redact",
    "lunarlight-registry",
    "lunarlight-secret",
    "lunarlight-signature",
    "lunarlight-signin",
    "lunarlight-webhook",
    "lunarlight-xml",
    "lunarlight-yaml",
    "quick-xml",
    "schemars",
    "serde",
    "serde_json",
    "toml",
];

/// The outside crates the destinations layer may name.
const DESTINATIONS: &[&str] = &[
    "jiff",
    "lunarlight-activitypub",
    "lunarlight-chat",
    "lunarlight-ci",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-http",
    "lunarlight-mail",
    "lunarlight-secret",
    "lunarlight-signature",
    "lunarlight-socket",
    "lunarlight-url",
    "lunarlight-webhook",
    "lunarlight-xml",
    "schemars",
    "serde",
    "serde_json",
];

/// The outside crates the stores layer may name.
const STORES: &[&str] = &[
    "jiff",
    "lunarlight-ci",
    "lunarlight-clock",
    "lunarlight-crypto",
    "lunarlight-forge",
    "lunarlight-http",
    "lunarlight-secret",
    "lunarlight-store",
    "lunarlight-store-dynamodb",
    "lunarlight-store-postgres-dialect",
    "schemars",
    "serde",
    "serde_json",
];

/// The outside crates the config layer may name.
const CONFIG: &[&str] = &[
    "jiff",
    "lunarlight-aws",
    "lunarlight-egress",
    "lunarlight-files",
    "lunarlight-http",
    "lunarlight-llm",
    "lunarlight-redact",
    "lunarlight-secret",
    "lunarlight-signature",
    "schemars",
    "serde",
    "serde_json",
    "toml",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_io_layer_names_outside_crates_without_a_list() {
        for layer in [
            Layer::Native,
            Layer::Serving,
            Layer::Drivers,
            Layer::Tooling,
        ] {
            assert!(outside_allowed(layer).is_empty(), "{layer:?}");
        }
    }

    #[test]
    fn each_crate_name_belongs_to_its_layer() {
        let cases = [
            ("herald-core", Layer::Core),
            ("herald-ports", Layer::Ports),
            ("herald-testing", Layer::Testing),
            ("herald-crypto", Layer::Native),
            ("herald-keys", Layer::Kits),
            ("herald-records", Layer::Kits),
            ("herald-peers", Layer::Kits),
            ("herald-aws", Layer::Kits),
            ("herald-chat", Layer::Kits),
            ("herald-oauth", Layer::Kits),
            ("herald-pages", Layer::Kits),
            ("herald-kinds", Layer::Kits),
            ("herald-environment", Layer::Native),
            ("herald-spin", Layer::Native),
            ("herald-fastly", Layer::Drivers),
            ("herald-wasi", Layer::Drivers),
            ("herald-pieces", Layer::Kits),
            ("herald-pieces-writer", Layer::Drivers),
            ("herald-wire", Layer::Kits),
            ("herald-models", Layer::Kits),
            ("herald-sources-forge", Layer::Sources),
            ("herald-dest-discord", Layer::Destinations),
            ("herald-store-sqlite", Layer::Stores),
            ("herald-config", Layer::Config),
            ("herald-flows", Layer::Flows),
            ("herald-compose", Layer::Composition),
            ("herald-app", Layer::Application),
            ("herald-native", Layer::Native),
            ("herald", Layer::Drivers),
            ("herald-wasm", Layer::Drivers),
            ("herald-server", Layer::Serving),
            ("herald-arch", Layer::Tooling),
            ("herald-live", Layer::Tooling),
        ];
        for (name, layer) in cases {
            assert_eq!(Layer::of(name), Some(layer), "{name}");
        }
    }

    #[test]
    fn a_name_no_layer_claims_has_no_layer() {
        assert_eq!(Layer::of("herald-misc"), None);
        assert_eq!(Layer::of("serde"), None);
    }

    #[test]
    fn only_native_serving_drivers_and_tooling_do_io() {
        let io: Vec<Layer> = [
            Layer::Core,
            Layer::Ports,
            Layer::Testing,
            Layer::Kits,
            Layer::Sources,
            Layer::Destinations,
            Layer::Stores,
            Layer::Config,
            Layer::Flows,
            Layer::Composition,
            Layer::Native,
            Layer::Serving,
            Layer::Drivers,
            Layer::Tooling,
        ]
        .into_iter()
        .filter(|layer| layer.does_io())
        .collect();
        assert_eq!(
            io,
            [
                Layer::Native,
                Layer::Serving,
                Layer::Drivers,
                Layer::Tooling
            ]
        );
        assert!(Layer::Native < Layer::Serving && Layer::Serving < Layer::Drivers);
    }

    #[test]
    fn a_layer_before_the_io_layers_names_only_its_allowed_outside_crates() {
        assert!(Layer::Core.allows_outside("lunarlight-url"));
        assert!(!Layer::Core.allows_outside("tokio"));
        assert!(Layer::Application.allows_outside("lunarlight-moth"));
        assert!(!Layer::Application.allows_outside("tokio"));
        assert!(!Layer::Ports.allows_outside("lunarlight-url"));
        assert!(Layer::Sources.allows_outside("serde_json"));
        assert!(!Layer::Sources.allows_outside("reqwest"));
        assert!(Layer::Sources.allows_outside("quick-xml"));
        assert!(!Layer::Destinations.allows_outside("quick-xml"));
        assert!(Layer::Testing.allows_outside("serde_json"));
        assert!(Layer::Ports.allows_outside("jiff"));
        assert!(Layer::Destinations.allows_outside("schemars"));
        assert!(Layer::Config.allows_outside("toml"));
        assert!(Layer::Composition.allows_outside("lunarlight-pace"));
        assert!(!Layer::Composition.allows_outside("async-lock"));
        assert!(!Layer::Composition.allows_outside("tokio"));
        assert!(!Layer::Stores.allows_outside("rusqlite"));
        assert!(!Layer::Config.allows_outside("tokio"));
        assert!(Layer::Flows.allows_outside("jiff"));
        assert!(!Layer::Flows.allows_outside("reqwest"));
        assert!(Layer::Kits.allows_outside("serde_json"));
        assert!(!Layer::Kits.allows_outside("lunarlight-url"));
        assert!(Layer::Testing < Layer::Kits && Layer::Kits < Layer::Sources);
    }

    #[test]
    fn the_io_layers_name_any_outside_crate() {
        assert!(Layer::Native.allows_outside("tokio"));
        assert!(Layer::Serving.allows_outside("hyper"));
        assert!(Layer::Drivers.allows_outside("axum"));
        assert!(Layer::Tooling.allows_outside("lunarlight-arch"));
        for layer in [
            Layer::Native,
            Layer::Serving,
            Layer::Drivers,
            Layer::Tooling,
        ] {
            assert_eq!(outside_allowed(layer), [] as [&str; 0]);
        }
    }
}
