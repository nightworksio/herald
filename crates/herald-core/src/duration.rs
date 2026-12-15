use std::fmt;

use jiff::SignedDuration;
use lunarlight_units::time;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};

/// A length of time in a config, as `250ms`, `45s`, `30m`, `12h`, `14d` or
/// `2w`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duration(pub SignedDuration);

impl JsonSchema for Duration {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Duration".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A length of time: a number and ms, s, m, h, d or w, as \"14d\".",
            "type": "string",
            "pattern": Self::PATTERN
        })
    }
}

impl Duration {
    /// The pattern the schema holds a length of time to: a number above 0
    /// and its unit.
    pub(crate) const PATTERN: &str = "^0*[1-9][0-9]*(ms|[smhdw])$";

    /// The length of time `text` writes, such as "7d", where it is one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Lasting::parse(text)
            .map(|lasting| lasting.0)
            .filter(|length| !length.is_zero())
            .map(Self)
    }

    /// The length of time as a config writes it, in its largest whole
    /// unit, such as "90d", and "0s" for none; `parse` reads it back.
    #[must_use]
    pub fn written(self) -> String {
        let written = time::write(self.0.unsigned_abs());
        if self.0.is_negative() {
            format!("-{written}")
        } else {
            written
        }
    }
}

/// What reads a length of time from a config's text: how it parses one,
/// and the lengths it takes, as an error says them.
struct Written<T>(fn(&str) -> Option<T>, &'static str);

impl<T> serde::de::Visitor<'_> for Written<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.1)
    }

    fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<T, E> {
        (self.0)(text).ok_or_else(|| E::invalid_value(serde::de::Unexpected::Str(text), &self))
    }
}

impl<'de> Deserialize<'de> for Duration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(Written(
            Self::parse,
            "a length of time such as \"250ms\", \"30s\", \"30m\", \"12h\", \"14d\" or \"2w\"",
        ))
    }
}

/// A length of time in a config that may be none at all, as `0s`, or as
/// a [`Duration`] writes one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lasting(pub SignedDuration);

impl Lasting {
    /// The pattern the schema holds a length of time that may be none to:
    /// a number and its unit.
    pub(crate) const PATTERN: &str = "^[0-9]+(ms|[smhdw])$";

    /// The length of time `text` writes, such as "10s" or "0s", where it
    /// is one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text.bytes().any(|byte| byte.is_ascii_whitespace()) {
            return None;
        }
        let length = time::read(text).ok()?;
        SignedDuration::try_from(length).ok().map(Self)
    }

    /// The length of time as a config writes it, as a [`Duration`] writes
    /// it; `parse` reads it back.
    #[must_use]
    pub fn written(self) -> String {
        Duration(self.0).written()
    }
}

impl JsonSchema for Lasting {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Lasting".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A length of time, none at all among them: a number and ms, s, m, h, d or w, as \"10s\" or \"0s\".",
            "type": "string",
            "pattern": Self::PATTERN
        })
    }
}

impl<'de> Deserialize<'de> for Lasting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(Written(
            Self::parse,
            "a length of time such as \"0s\", \"250ms\", \"10s\" or \"1m\"",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_is_written_in_its_largest_whole_unit_and_read_back() {
        for text in ["250ms", "45s", "30m", "12h", "90d", "2w", "1500ms", "61s"] {
            let duration = Duration::parse(text).unwrap();
            assert_eq!(duration.written(), text);
            assert_eq!(Duration::parse(&duration.written()), Some(duration));
        }
        assert_eq!(Duration(SignedDuration::from_hours(48)).written(), "2d");
        assert_eq!(Duration(SignedDuration::ZERO).written(), "0s");
        assert_eq!(
            Duration(SignedDuration::from_millis(-1500)).written(),
            "-1500ms"
        );
    }

    #[test]
    fn a_duration_is_a_number_and_a_unit() {
        let cases = [
            ("45s", 45),
            ("30m", 1_800),
            ("12h", 43_200),
            ("14d", 1_209_600),
            ("2w", 1_209_600),
        ];
        assert_eq!(
            Duration::parse("250ms"),
            Some(Duration(SignedDuration::from_millis(250)))
        );
        for text in ["ms", "0ms", "-5ms", "+5ms", "1.5ms"] {
            assert_eq!(Duration::parse(text), None, "{text}");
        }
        for (text, seconds) in cases {
            assert_eq!(
                Duration::parse(text),
                Some(Duration(SignedDuration::from_secs(seconds))),
                "{text}"
            );
        }
        for text in [
            "",
            "d",
            "14",
            "14y",
            "0d",
            "-1d",
            "+5m",
            "1.5h",
            "30 m",
            " 30m",
            "30m\n",
            "9007199254741s",
            "99999999999999999w",
        ] {
            assert_eq!(Duration::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_duration_is_read_from_its_text_and_a_wrong_one_says_what_was_expected() {
        assert_eq!(
            serde_json::from_str::<Duration>(r#""2w""#).unwrap(),
            Duration(SignedDuration::from_secs(1_209_600))
        );
        assert_eq!(
            serde_json::from_str::<Duration>(r#""2y""#)
                .unwrap_err()
                .to_string(),
            "invalid value: string \"2y\", expected a length of time such as \"250ms\", \"30s\", \"30m\", \"12h\", \"14d\" or \"2w\" at line 1 column 4"
        );
    }

    #[test]
    fn the_schema_holds_a_duration_to_its_pattern() {
        let schema = schemars::schema_for!(Duration);
        assert_eq!(
            schema.get("pattern").and_then(|pattern| pattern.as_str()),
            Some("^0*[1-9][0-9]*(ms|[smhdw])$")
        );
        assert_eq!(
            schema.get("type").and_then(|kind| kind.as_str()),
            Some("string")
        );
    }

    #[test]
    fn a_lasting_is_none_at_all_or_a_duration() {
        for text in ["0s", "0ms", "00m", "0h", "0d", "0w"] {
            assert_eq!(
                Lasting::parse(text),
                Some(Lasting(SignedDuration::ZERO)),
                "{text}"
            );
        }
        assert_eq!(
            Lasting::parse("10s"),
            Some(Lasting(SignedDuration::from_secs(10)))
        );
        for text in [
            "", "s", "ms", "0", "0y", "-0s", "+0s", "0.0s", "1.5s", "10", " 0s", "0 s",
        ] {
            assert_eq!(Lasting::parse(text), None, "{text}");
        }
        assert_eq!(
            serde_json::from_str::<Lasting>(r#""0s""#).unwrap(),
            Lasting(SignedDuration::ZERO)
        );
        assert_eq!(
            serde_json::from_str::<Lasting>(r#""-1s""#)
                .unwrap_err()
                .to_string(),
            "invalid value: string \"-1s\", expected a length of time such as \"0s\", \"250ms\", \"10s\" or \"1m\" at line 1 column 5"
        );
        for (text, written) in [
            ("00m", "0s"),
            ("0w", "0s"),
            ("60s", "1m"),
            ("250ms", "250ms"),
        ] {
            let lasting = Lasting::parse(text).unwrap();
            assert_eq!(lasting.written(), written, "{text}");
            assert_eq!(Lasting::parse(written), Some(lasting), "{text}");
        }
        let schema = schemars::schema_for!(Lasting);
        assert_eq!(
            schema.get("pattern").and_then(|pattern| pattern.as_str()),
            Some("^[0-9]+(ms|[smhdw])$")
        );
    }
}
