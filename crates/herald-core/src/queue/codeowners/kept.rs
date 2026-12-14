//! A CODEOWNERS file's text, kept in the store beside the pull requests
//! with the validator its forge answered with, so a file unchanged since
//! is not downloaded again (ADR-0074).

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{Codeowners, Dialect};
use crate::SourceName;

/// The form a kept read is written in: a record of another form is read
/// again in full.
pub const KEPT_CODEOWNERS: u32 = 2;

/// Which file a kept read is of: a source's, of a repository by its full
/// path in lower case, at a branch or, where none, the default branch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CodeownersKey {
    /// The source that read it.
    pub source: SourceName,
    /// The repository's full path, in lower case.
    pub repository: String,
    /// The branch it was read at, or none for the default branch.
    pub reference: Option<String>,
}

/// A CODEOWNERS file's text, with the validator its forge answered with
/// and the bounds it was read under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptCodeowners {
    /// Which file it is.
    pub key: CodeownersKey,
    /// The form it is written in: [`KEPT_CODEOWNERS`] where this herald
    /// wrote it.
    pub form: u32,
    /// The place it was found at.
    pub path: String,
    /// The validator its forge answered it with.
    pub etag: String,
    /// When herald last read it in full.
    pub at: Timestamp,
    /// The most bytes and the most areas it was read under.
    pub most: (usize, usize),
    file: Form,
}

/// A read file's forge and text: a record of an older form holds no text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Form {
    dialect: Dialect,
    text: Option<String>,
}

impl KeptCodeowners {
    /// `file`, found at `place.0` and answered with the validator
    /// `place.1`, read under `read.0` at `read.1`, as kept under `key`:
    /// none where it was refused unread, or its record is longer than the
    /// bytes of the file it was read under.
    #[must_use]
    pub fn of(
        key: CodeownersKey,
        (path, etag): (&str, &str),
        file: &Codeowners,
        (most, at): ((usize, usize), Timestamp),
    ) -> Option<Self> {
        let text = file.text.clone()?;
        let kept = Self {
            key,
            form: KEPT_CODEOWNERS,
            path: path.to_owned(),
            etag: etag.to_owned(),
            at,
            most,
            file: Form {
                dialect: file.dialect,
                text: Some(text),
            },
        };
        serde_json::to_vec(&kept)
            .is_ok_and(|written| written.len() <= most.0)
            .then_some(kept)
    }

    /// Whether it was read as a file of `dialect` is read under `most`, in
    /// the form this herald writes: only then is its validator asked with.
    #[must_use]
    pub fn fits(&self, dialect: Dialect, most: (usize, usize)) -> bool {
        self.form == KEPT_CODEOWNERS && self.file.dialect == dialect && self.most == most
    }

    /// The file read again from its text, under the bounds it was read
    /// under: none where it holds no text, or more bytes than it was read
    /// under.
    #[must_use]
    pub fn file(&self) -> Option<Codeowners> {
        let text = self.file.text.as_deref()?;
        (text.len() <= self.most.0).then(|| Codeowners::read(self.file.dialect, text, self.most.1))
    }
}

#[cfg(test)]
mod tests;
