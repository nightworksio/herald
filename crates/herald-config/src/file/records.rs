//! What every store that keeps records reads beside its kind's own
//! options.

use herald_core::{Attempts, Duration};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};
use toml::Spanned;

/// What every store that keeps records reads beside its kind's own
/// options: how long it keeps them, and how many times it tries a write.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordsFile {
    /// How long a webhook delivery's id is kept after it was admitted, so a
    /// replay of it is refused (ADR-0013); "7d" where absent, and at least
    /// "3d", longer than any sender goes on retrying a delivery.
    #[serde(rename = "keep_deliveries")]
    #[schemars(with = "Option<Duration>")]
    pub(crate) deliveries: Option<Spanned<Duration>>,
    /// How long a ledger entry, and where each of its deliveries to a
    /// follower's inbox stands, is kept after a run last claimed it or
    /// marked it found again: a poll that finds an item a listing tells by
    /// its identity alone marks its entry found at most once each half of
    /// it; "90d" where absent.
    #[serde(rename = "keep_ledger")]
    pub(crate) ledger: Option<Keep>,
    /// How long a Note herald's ActivityPub actors published is kept, and
    /// served by its id; "forever" where absent.
    #[serde(rename = "keep_notes")]
    pub(crate) notes: Option<Keep>,
    /// How long what a model answered a task is kept, and reused while
    /// the pull request it decided of is unchanged; "30d" where absent.
    #[serde(rename = "keep_decisions")]
    pub(crate) decisions: Option<Keep>,
    /// How long a pull request kept mode keeps is kept after it closed;
    /// "30d" where absent (ADR-0061).
    #[serde(rename = "keep_pulls")]
    pub(crate) pulls: Option<Keep>,
    /// How long a day of what herald did is kept (ADR-0099); "14d" where
    /// absent, at most "365d".
    #[serde(rename = "keep_activity")]
    #[schemars(with = "Option<Duration>")]
    pub(crate) keep_activity: Option<Spanned<Duration>>,
    /// Whether what herald did with each event, each press and each
    /// inbound request it refused is kept (ADR-0099): `false` keeps none,
    /// and `{ most = 2000, refusals_every = "1m" }` keeps at most that many
    /// entries a day, from 1 to 10000, counting the rest, and writes the
    /// requests refused at one place for one reason at most that often,
    /// from "1m" to "1h" (ADR-0104); kept, 2000 a day, refusals written at
    /// most once a minute, where absent.
    #[schemars(with = "Option<ActivityFile>")]
    pub(crate) activity: Option<Spanned<ActivityFile>>,
    /// How many times a write that lost a race to an unrelated write, or
    /// that met an unreachable store and was read back as not made, is
    /// tried.
    pub(crate) attempts: Option<Attempts>,
}

impl RecordsFile {
    /// Its keys, as the config spells them.
    pub(crate) const KEYS: [&str; 8] = [
        "keep_deliveries",
        "keep_ledger",
        "keep_notes",
        "keep_decisions",
        "keep_pulls",
        "keep_activity",
        "activity",
        "attempts",
    ];
}

/// Whether what herald did is kept, and how many entries a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum ActivityFile {
    /// `false` keeps none; `true` keeps it as where absent.
    Kept(bool),
    /// Kept, within these bounds.
    Bounded(ActivityTable),
}

/// How many entries a day of what herald did keeps, and how often the
/// requests it refused are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActivityTable {
    /// The most entries a day keeps, from 1 to 10000, and no more than one
    /// record of the store holds; the rest are counted. 2000 where absent.
    pub(crate) most: Option<usize>,
    /// How often, at most, the requests refused at one place for one
    /// reason are written, those refused between counted and written with
    /// the next, from "1m" to "1h"; "1m" where absent (ADR-0104).
    pub(crate) refusals_every: Option<herald_core::Duration>,
}

/// How long a store keeps a kind of record: a length of time, or for ever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    /// For ever.
    Forever,
    /// For this long.
    For(Duration),
}

impl Keep {
    const FOREVER: &str = "forever";

    /// How long, or `None` for ever.
    pub(crate) const fn kept(self) -> Option<jiff::SignedDuration> {
        match self {
            Self::Forever => None,
            Self::For(duration) => Some(duration.0),
        }
    }
}

impl JsonSchema for Keep {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Keep".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A length of time, or \"forever\".",
            "anyOf": [generator.subschema_for::<Duration>(), { "const": Self::FOREVER }]
        })
    }
}

impl<'de> Deserialize<'de> for Keep {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text == Self::FOREVER {
            return Ok(Self::Forever);
        }
        Duration::deserialize(serde::de::value::StrDeserializer::<D::Error>::new(&text))
            .map(Self::For)
            .map_err(|_: D::Error| {
                serde::de::Error::invalid_value(
                    serde::de::Unexpected::Str(&text),
                    &"a length of time such as \"90d\", or \"forever\"",
                )
            })
    }
}
