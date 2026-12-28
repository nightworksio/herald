//! Records as an earlier herald kept them on a branch: on GitHub and Forgejo
//! each the file its path names, and on GitLab a directory of that name
//! holding a `born` file and one file for each version, named for it.

use std::collections::BTreeMap;

use lunarlight_forge::{
    Confirming, Entry, EntryKind, Error, File, FileAt, Forge, Kind, Repository, Revision, run,
};
use lunarlight_http::Http;
use lunarlight_store::{Pair, StoreError};
use lunarlight_store_forge::Moving;

use super::key;
use super::moving::failed;
use crate::{paths, seal};

/// What the name of every record ends with.
const RECORD: &str = ".json";

/// The file whose presence says a record is there, on GitLab.
const BORN: &str = "born";

/// The version a record is written at first, on GitLab: in the one commit
/// that makes its `born` file.
const FIRST: u64 = 1;

/// A record kept in files of its own.
pub(super) struct Kept {
    /// Where the record is kept, whatever the files.
    path: String,
    /// The file that holds it.
    file: String,
    /// The revision of `file`, where the branch's tree gives it.
    revision: Option<Revision>,
    /// The files that go with it.
    beside: Vec<String>,
    /// Whether every file beside it is of the commit that made `file`.
    together: bool,
    /// Whether it lacks no file a record is kept in.
    whole: bool,
}

/// The versions of a record a directory on GitLab holds.
#[derive(Default)]
struct Versions {
    born: bool,
    numbers: Vec<u64>,
}

/// The version a file named `name` holds, where its name is one written as
/// herald wrote it.
fn version(name: &str) -> Option<u64> {
    name.parse()
        .ok()
        .filter(|version: &u64| *version > 0 && version.to_string() == name)
}

/// Why the record at `path` is not moved: it was written in part.
fn half(path: &str) -> StoreError {
    StoreError::refused(format_args!(
        "{path} is half a record, a {BORN} file without a version or a version without one; delete the directory {path} from the branch, or put back what it lacks"
    ))
}

/// Whether the entry at `path` is a file, or one git marks executable.
fn is_file(entry: &Entry) -> bool {
    matches!(entry.kind(), EntryKind::File | EntryKind::Executable)
}

impl Versions {
    /// The record at `path` these versions are of.
    ///
    /// # Errors
    ///
    /// Where it has no version.
    fn kept(mut self, path: &str) -> Result<Kept, StoreError> {
        self.numbers.sort_unstable();
        let newest = self.numbers.pop().ok_or_else(|| half(path))?;
        let born = self.born.then(|| format!("{path}/{BORN}"));
        let older = self.numbers.iter().map(|number| format!("{path}/{number}"));
        Ok(Kept {
            path: path.to_owned(),
            file: format!("{path}/{newest}"),
            revision: None,
            beside: born.into_iter().chain(older).collect(),
            together: newest == FIRST,
            whole: self.born,
        })
    }
}

/// The records an earlier herald kept, as a read of `repository` at one
/// branch or commit finds them.
pub(super) struct Old<'a, H> {
    repository: &'a Repository,
    http: &'a H,
    at: String,
}

impl<'a, H: Http> Old<'a, H> {
    /// Those the branch or commit `at` holds.
    pub(super) fn at(repository: &'a Repository, http: &'a H, at: &str) -> Self {
        Self {
            repository,
            http,
            at: at.to_owned(),
        }
    }

    /// Those the commit `branch` is at holds: read at one commit, no file is
    /// taken for another it became meanwhile.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, or says the branch is not there.
    pub(super) async fn head(
        repository: &'a Repository,
        http: &'a H,
        branch: &str,
    ) -> Result<Self, StoreError> {
        let head = run(repository.branch(branch).map_err(failed)?, http)
            .await
            .map_err(failed)?
            .ok_or_else(|| StoreError::unavailable("the branch was listed and is not there"))?;
        Ok(Self::at(repository, http, head.sha()))
    }

    /// Every entry `listing` finds, and none where nothing is there.
    async fn entries(&self, listing: Result<Confirming, Error>) -> Result<Vec<Entry>, StoreError> {
        match run(listing.map_err(failed)?, self.http)
            .await
            .map_err(failed)?
        {
            Some(listed) if !listed.whole() => Err(StoreError::refused(
                "the branch holds more files than herald reads",
            )),
            Some(listed) => Ok(listed.into_items()),
            None => Ok(Vec::new()),
        }
    }

    /// The entries at the root that records are kept at or below.
    pub(super) async fn kept(&self) -> Result<Vec<Entry>, StoreError> {
        let numbered = self.repository.forge() == Forge::GitLab;
        let mut entries = self
            .entries(self.repository.confirmed_directory(&self.at, None))
            .await?;
        entries.retain(|entry| {
            let alone = paths::ALONE.contains(&entry.path());
            if entry.kind() == EntryKind::Directory {
                paths::DIRECTORIES.contains(&entry.path()) || (numbered && alone)
            } else {
                alone && !numbered && is_file(entry)
            }
        });
        Ok(entries)
    }

    /// Every record found by the names of its files.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, lists the branch in part, or the
    /// branch holds half a record.
    pub(super) async fn records(&self) -> Result<Vec<Kept>, StoreError> {
        let mut files = Vec::new();
        for entry in self.kept().await? {
            if entry.kind() == EntryKind::Directory {
                let below = self.repository.confirmed_tree(&self.at, Some(entry.path()));
                files.extend(self.entries(below).await?.into_iter().filter(is_file));
            } else {
                files.push(entry);
            }
        }
        if self.repository.forge() == Forge::GitLab {
            return numbered(&files);
        }
        Ok(files
            .iter()
            .filter(|file| file.path().ends_with(RECORD))
            .map(|file| Kept {
                path: file.path().to_owned(),
                file: file.path().to_owned(),
                revision: Some(Revision::new(file.sha())),
                beside: Vec::new(),
                together: true,
                whole: true,
            })
            .collect())
    }

    /// Each of `kept` that is a sealed record, to be moved with the files it
    /// is kept in. A file that is none is left where it is.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, or a sealed record is half a record.
    pub(super) async fn read(&self, kept: &[Kept]) -> Result<Vec<Moving>, StoreError> {
        let mut moves = Vec::with_capacity(kept.len());
        for (one, text) in kept.iter().zip(self.texts(kept).await?) {
            let (value, revision) = match (text, &one.revision) {
                (Some(text), Some(revision)) => (text, revision.clone()),
                _ => {
                    let Some(file) = self.file(&one.file).await? else {
                        continue;
                    };
                    let revision = file.revision().clone();
                    (file.into_content(), revision)
                }
            };
            if !seal::sealing(&value) {
                continue;
            }
            if !one.whole {
                return Err(half(&one.path));
            }
            let pair = Pair {
                key: key(&one.path),
                value,
            };
            let mut moving = Moving::new(pair).kept_in(&one.file, revision.clone());
            for beside in &one.beside {
                let made = if one.together {
                    revision.clone()
                } else {
                    let file = self.file(beside).await?;
                    file.ok_or_else(|| half(&one.path))?.revision().clone()
                };
                moving = moving.kept_in(beside, made);
            }
            moves.push(moving);
        }
        Ok(moves)
    }

    /// What the forge's GraphQL API answers of the file of each of `kept`:
    /// nothing of any on GitLab, whose answer gives no revision of a file,
    /// where the forge has none, or where it refuses the query.
    async fn texts(&self, kept: &[Kept]) -> Result<Vec<Option<Vec<u8>>>, StoreError> {
        let none = || vec![None; kept.len()];
        if self.repository.forge() == Forge::GitLab {
            return Ok(none());
        }
        let files: Vec<FileAt> = kept
            .iter()
            .map(|one| FileAt::new(&self.at, &one.file))
            .collect();
        let Ok(reading) = self.repository.texts(&files) else {
            return Ok(none());
        };
        match run(reading, self.http).await {
            Err(error) if error.transient() => Err(failed(error)),
            read => Ok(read.unwrap_or_else(|_| none())),
        }
    }

    /// The file at `path`, and none where what is there is no file or is
    /// longer than herald reads, as no record of its is.
    async fn file(&self, path: &str) -> Result<Option<File>, StoreError> {
        let reading = self.repository.file(&self.at, path).map_err(failed)?;
        match run(reading, self.http).await {
            Ok(Some(file)) => Ok(Some(file)),
            Ok(None) => Err(StoreError::unavailable(format_args!(
                "{path} is listed on the branch and was not read there"
            ))),
            Err(error) if matches!(error.reason(), Kind::NotAFile | Kind::TooLong) => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }
}

/// The records `files` keep as numbered versions, each in a directory of its
/// own.
///
/// # Errors
///
/// Where a directory holds a `born` file and no version.
fn numbered(files: &[Entry]) -> Result<Vec<Kept>, StoreError> {
    let mut held: BTreeMap<&str, Versions> = BTreeMap::new();
    for file in files {
        let Some((path, name)) = file.path().rsplit_once('/') else {
            continue;
        };
        if !path.ends_with(RECORD) {
            continue;
        }
        if name == BORN {
            held.entry(path).or_default().born = true;
        } else if let Some(number) = version(name) {
            held.entry(path).or_default().numbers.push(number);
        }
    }
    held.into_iter()
        .map(|(path, versions)| versions.kept(path))
        .collect()
}
