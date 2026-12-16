//! A message of herald's own in parts, each said on a line of its own.

use std::fmt;

/// A message of herald's own in parts, such as each secret a run could not
/// read, each said on a line of its own. The parts are those it was made
/// of, never read from the line breaks in its text: a part that holds a
/// line break from a name or an answer herald was handed stays one part,
/// and where it is said that break is written as its escape.
///
/// It is written as its parts joined by `\n`, for a log or an answer that
/// carries the message as one text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines(Vec<String>);

impl Lines {
    /// Each part, in order.
    #[must_use]
    pub fn parts(&self) -> &[String] {
        &self.0
    }

    /// It, with `part` after its parts.
    #[must_use]
    pub fn and(mut self, part: impl Into<String>) -> Self {
        self.0.push(part.into());
        self
    }

    /// Each part, in order, owned.
    #[must_use]
    pub fn into_parts(self) -> Vec<String> {
        self.0
    }
}

impl From<String> for Lines {
    fn from(part: String) -> Self {
        Self(vec![part])
    }
}

impl From<&str> for Lines {
    fn from(part: &str) -> Self {
        Self::from(part.to_owned())
    }
}

impl FromIterator<String> for Lines {
    fn from_iter<I: IntoIterator<Item = String>>(parts: I) -> Self {
        Self(parts.into_iter().collect())
    }
}

impl fmt::Display for Lines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = self.0.iter();
        if let Some(first) = parts.next() {
            f.write_str(first)?;
        }
        for part in parts {
            f.write_str("\n")?;
            f.write_str(part)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Lines;

    #[test]
    fn a_part_that_holds_a_line_break_stays_one_part() {
        let lines: Lines = ["one\ntwo".to_owned(), "three".to_owned()]
            .into_iter()
            .collect();
        assert_eq!(lines.parts(), ["one\ntwo", "three"]);
        assert_eq!(lines.to_string(), "one\ntwo\nthree");
    }

    #[test]
    fn one_text_is_one_part() {
        assert_eq!(Lines::from("why").into_parts(), ["why"]);
        assert_eq!(Lines::from("why").and("then").parts(), ["why", "then"]);
        assert_eq!(Lines::from("why".to_owned()).to_string(), "why");
    }

    #[test]
    fn no_part_is_written_as_nothing() {
        let lines = Lines::default();
        assert_eq!(lines.to_string(), "");
        assert_eq!(lines.into_parts(), Vec::<String>::new());
    }
}
