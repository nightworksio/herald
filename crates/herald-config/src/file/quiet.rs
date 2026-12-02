use std::fmt;

use herald_core::{Kind, QuietDeliver, QuietEdits};
use schemars::JsonSchema;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use crate::views::DayFile;

/// A window of quiet hours, in which a route holds what comes and announces
/// it when the window ends (ADR-0096).
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "Quiet")]
pub(crate) struct QuietFile {
    /// When it begins and ends, each "HH:MM"; it may cross midnight, and
    /// its ends differ.
    #[schemars(with = "[String; 2]", example = QuietFile::BETWEEN)]
    pub(crate) between: Spanned<Vec<String>>,
    /// The days it begins on, every day where empty.
    #[serde(default)]
    pub(crate) days: Vec<DayFile>,
    /// Whether Saturday and Sunday are also quiet all day; false where
    /// absent.
    #[serde(default)]
    pub(crate) weekends: bool,
    /// The IANA time zone `between` and `days` are read in, such as
    /// "Europe/Amsterdam": "UTC" where absent.
    #[schemars(with = "Option<String>", example = QuietFile::ZONE)]
    pub(crate) zone: Option<Spanned<String>>,
    /// How what was held is announced when the quiet hours end: as one
    /// group through the route's template (`one`, where absent), or one by
    /// one in the order it came (`each`); the windows of a list that give it
    /// give it alike.
    #[schemars(with = "Option<QuietDeliver>")]
    pub(crate) deliver: Option<Spanned<QuietDeliver>>,
    /// The kinds never held: `["alert"]` where absent; the windows of a
    /// list that give it give it alike. Quiet hours a preset writes keep
    /// urgent each kind its route's destination keeps urgent, or `alert`
    /// where the destination keeps no quiet hours.
    #[schemars(with = "Option<Vec<Kind>>")]
    pub(crate) urgent: Option<Spanned<Vec<Spanned<Kind>>>>,
    /// How many held events one announcement takes, the rest in the next:
    /// 50 where absent, from 1 to 100; the windows of a list that give it
    /// give it alike.
    #[schemars(with = "Option<usize>", range(min = 1, max = 100))]
    pub(crate) most: Option<Spanned<usize>>,
    /// Whether an edit of a post the route made before goes through
    /// (`send`, where absent) or is held too (`hold`); the windows of a list
    /// that give it give it alike.
    #[schemars(with = "Option<QuietEdits>")]
    pub(crate) edits: Option<Spanned<QuietEdits>>,
}

impl QuietFile {
    /// The window the schema shows as an example.
    pub(crate) const BETWEEN: [&str; 2] = ["19:00", "08:00"];
    /// The zone the schema and the loader's errors show as an example.
    pub(crate) const ZONE: &str = "Europe/Amsterdam";
}

/// A destination's quiet hours, for every route to it: one window, or
/// several.
#[derive(Debug, JsonSchema)]
#[serde(untagged)]
#[serde(rename = "QuietHours")]
pub(crate) enum QuietsFile {
    /// One window.
    One(Box<QuietFile>),
    /// Several windows.
    Many(Vec<QuietFile>),
}

/// A route's quiet hours, in place of its destination's: one window,
/// several, or `false` to keep none.
#[derive(Debug, JsonSchema)]
#[serde(untagged)]
#[serde(rename = "RouteQuietHours")]
pub(crate) enum RouteQuietFile {
    /// `false`: none, whatever its destination keeps.
    Off(bool),
    /// Its own.
    Kept(QuietsFile),
}

impl QuietsFile {
    /// Its windows.
    pub(crate) fn windows(self) -> Vec<QuietFile> {
        match self {
            Self::One(one) => vec![*one],
            Self::Many(many) => many,
        }
    }

    /// Its first window, where it has one.
    pub(crate) fn first(&self) -> Option<&QuietFile> {
        match self {
            Self::One(one) => Some(one),
            Self::Many(many) => many.first(),
        }
    }
}

/// What reads quiet hours as the value at hand is written: a table, a list
/// of tables, or a boolean; each read straight from the file, so every key
/// keeps where it is written.
struct Reading;

impl<'de> Visitor<'de> for Reading {
    type Value = RouteQuietFile;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a table of quiet hours, a list of them, or false")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
        Ok(RouteQuietFile::Off(value))
    }

    fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        QuietFile::deserialize(de::value::MapAccessDeserializer::new(map))
            .map(|one| RouteQuietFile::Kept(QuietsFile::One(Box::new(one))))
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        Vec::<QuietFile>::deserialize(de::value::SeqAccessDeserializer::new(seq))
            .map(|many| RouteQuietFile::Kept(QuietsFile::Many(many)))
    }
}

impl<'de> Deserialize<'de> for RouteQuietFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Reading)
    }
}
