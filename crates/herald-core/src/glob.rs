use std::fmt;

use lunarlight_glob::{Error, Limits, Options};

/// A pattern a name is matched against, ignoring case: `*` stands for any
/// run of characters, `?` for any one, `[...]` for any one it lists or
/// ranges over (`[!...]` or `[^...]` for any one it does not), and every
/// other character for itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glob {
    written: String,
    read: lunarlight_glob::Glob,
}

/// Why a glob could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAGlob(String);

impl fmt::Display for NotAGlob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Glob {
    /// How a glob is read: over a whole name, its classes read, and a class
    /// written wrongly refused, at any length.
    const OPTIONS: Options = Options::new()
        .segments(false)
        .classes(true)
        .strict(true)
        .limits(Limits::new().bytes(usize::MAX));

    /// The glob `text` writes.
    ///
    /// # Errors
    ///
    /// Where a `[` is never closed, or closes with nothing in it, and where
    /// a range in it runs from a later character to an earlier one.
    pub fn new(text: &str) -> Result<Self, NotAGlob> {
        let read = lunarlight_glob::Glob::with(&text.to_lowercase(), Self::OPTIONS).map_err(
            |error| {
                NotAGlob(match error {
                    Error::Backward => format!(
                        "\"{text}\" ranges backward in a [, from a later character to an earlier one; write the earlier one first"
                    ),
                    _ => format!(
                        "\"{text}\" opens a [ it never closes with a character in it; close it, or write [[] for a [ itself"
                    ),
                })
            },
        )?;
        Ok(Self {
            written: text.to_owned(),
            read,
        })
    }

    /// How narrowly it names: whether it holds no wildcard, then how many
    /// characters it names as themselves. A narrower glob orders after a
    /// wider one.
    #[must_use]
    pub fn specificity(&self) -> (bool, usize) {
        (self.read.is_literal(), self.read.literal_characters())
    }

    /// The glob, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// Whether the whole of `name` matches, ignoring case.
    #[must_use]
    pub fn matches(&self, name: &str) -> bool {
        self.read.matches(&name.to_lowercase())
    }

    /// Whether some name could match both it and `other`, ignoring case.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.read.overlaps(&other.read)
    }
}

/// Whether the whole of `text` matches `parts` in turn, each a run of any
/// characters where `any` says so and otherwise one character it `takes`.
pub(crate) fn wildcards<P>(
    parts: &[P],
    any: impl Fn(&P) -> bool,
    takes: impl Fn(&P, char) -> bool,
    text: &[char],
) -> bool {
    let mut matched = vec![true];
    matched.resize(text.len() + 1, false);
    for part in parts {
        matched = if any(part) {
            let mut reached = false;
            matched
                .iter()
                .map(|&before| {
                    reached |= before;
                    reached
                })
                .collect()
        } else {
            std::iter::once(false)
                .chain(
                    matched
                        .iter()
                        .zip(text)
                        .map(|(&before, &character)| before && takes(part, character)),
                )
                .collect()
        };
    }
    matched.last().copied().unwrap_or_default()
}

impl fmt::Display for Glob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glob(text: &str) -> Glob {
        Glob::new(text).unwrap()
    }

    #[test]
    fn two_globs_overlap_where_some_name_matches_both() {
        let overlap = |one: &str, other: &str| {
            let (one, other) = (Glob::new(one).unwrap(), Glob::new(other).unwrap());
            assert_eq!(one.overlaps(&other), other.overlaps(&one));
            one.overlaps(&other)
        };
        assert!(overlap("plugin-*", "*-sonarr"));
        assert!(overlap("a*", "abc"));
        assert!(overlap("abc", "a*"));
        assert!(overlap("a*", "a"));
        assert!(overlap("a", "a*"));
        assert!(overlap("PLUGIN-a", "plugin-?"));
        assert!(overlap("*", ""));
        assert!(overlap("a*b", "a*b*"));
        assert!(overlap("[a-c]x", "[b-d]?"));
        assert!(overlap("[!a]x", "[b]x"));
        assert!(overlap("*a*", "*b*"));
        assert!(!overlap("plugin-*", "web-*"));
        assert!(!overlap("a?", "a"));
        assert!(!overlap("[a-b]x", "[c-d]x"));
        assert!(!overlap("a", ""));
        assert!(!overlap("x[a]", "x[b]"));
    }

    #[test]
    fn a_negated_class_overlaps_another_class_only_where_a_character_is_in_both() {
        for (one, other) in [("[!a]x", "[a]x"), ("[!a-z]", "[b-c]"), ("x[!0-9]", "x[5]")] {
            let (one, other) = (glob(one), glob(other));
            assert!(!one.overlaps(&other), "{one} {other}");
            assert!(!other.overlaps(&one), "{other} {one}");
        }
        assert!(glob("[!a]x").overlaps(&glob("[a-b]x")));
    }

    #[test]
    fn a_glob_without_wildcards_is_narrowest_and_more_named_characters_narrower() {
        let narrow = |text: &str| Glob::new(text).unwrap().specificity();
        assert_eq!(narrow("plugin-sonarr"), (true, 13));
        assert_eq!(narrow("plugin-*"), (false, 7));
        assert_eq!(narrow("plugin-[ab]?"), (false, 7));
        assert_eq!(narrow("*"), (false, 0));
        assert_eq!(narrow(""), (true, 0));
        assert!(narrow("*") < narrow("p*") && narrow("plugin-*") < narrow("plugin-a"));
    }

    #[test]
    fn a_glob_matches_whole_names_ignoring_case() {
        let plugins = glob("Plugin-*");
        assert!(plugins.matches("plugin-sonarr"));
        assert!(plugins.matches("PLUGIN-"));
        assert!(!plugins.matches("lemonfiber-plugin-x"));
        assert!(glob("lemon?iber").matches("LemonFiber"));
        assert!(!glob("lemon?iber").matches("lemonfiber-x"));
        assert!(glob("*").matches(""));
        assert!(glob("").matches(""));
        assert!(!glob("").matches("a"));
        assert!(glob("a*b*c").matches("aXXbYc"));
        assert!(!glob("a*b*c").matches("aXXcYb"));
        assert_eq!(plugins.as_str(), "Plugin-*");
        assert_eq!(plugins.to_string(), "Plugin-*");
    }

    #[test]
    fn a_class_matches_one_character_it_lists_or_ranges_over() {
        let tiers = glob("tier-[a-c0]");
        assert!(tiers.matches("tier-b"));
        assert!(tiers.matches("TIER-B"));
        assert!(tiers.matches("tier-0"));
        assert!(!tiers.matches("tier-d"));
        assert!(!tiers.matches("tier-bb"));
        assert_eq!(
            Glob::new("[c-a]").map_err(|refused| refused.to_string()),
            Err("\"[c-a]\" ranges backward in a [, from a later character to an earlier one; write the earlier one first".to_owned())
        );
        for negated in ["x[!0-9]", "x[^0-9]"] {
            assert!(glob(negated).matches("xa"), "{negated}");
            assert!(!glob(negated).matches("x5"), "{negated}");
        }
        assert!(glob("[]]").matches("]"));
        assert!(glob("[[]").matches("["));
        assert!(glob("[a-]").matches("-"));
        assert!(glob("[a-]").matches("a"));
        assert!(!glob("[a-]").matches("b"));
        assert!(glob("[!a]").matches("!"));
        assert!(glob("[^a]").matches("^"));
        assert!(glob("[ab]c?").matches("acx"));
        assert!(!glob("[ab]c?").matches("ac"));
    }

    #[test]
    fn a_class_never_closed_is_refused() {
        for unclosed in ["plugin-[a-z", "[", "[!", "[]"] {
            assert_eq!(
                Glob::new(unclosed).map_err(|refused| refused.to_string()),
                Err(format!(
                    "\"{unclosed}\" opens a [ it never closes with a character in it; close it, or write [[] for a [ itself"
                )),
                "{unclosed}"
            );
        }
    }
}
