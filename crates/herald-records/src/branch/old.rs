//! Records as an earlier herald kept them on a branch: on GitHub and Forgejo
//! each the file its path names, and on GitLab a directory of that name
//! holding a `born` file and one file for each version, named for it.

use std::collections::BTreeMap;

use lunarlight_forge::{
    Confirming, Entry, EntryKind, Error, File, FileRead, Forge, MOST_TEXTS, Repository, run,
};
use lunarlight_http::Http;
use lunarlight_store::{Pair, StoreError};
use lunarlight_store_forge::{Moving, store_error};

use super::key;
use crate::paths;
use crate::place::Place;
use crate::seal::{self, Seal};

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

/// The path the store keeps the record at `path` at, and `value`, the sealed
/// record there, as it is kept at it: sealed anew where its name is
/// shortened, as a seal is over a record's path; none where `seal` does not
/// open that one.
fn named(seal: Option<&Seal>, path: &str, value: Vec<u8>) -> Option<(String, Vec<u8>)> {
    let place = Place::record(path);
    let value = match place.earlier() {
        Some(earlier) => {
            let seal = seal?;
            seal.sealed(place.path(), &seal.opened(earlier, &value).ok()?)
        }
        None => value,
    };
    Some((place.path().to_owned(), value))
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
        let head = run(repository.branch(branch).map_err(store_error)?, http)
            .await
            .map_err(store_error)?
            .ok_or_else(|| StoreError::unavailable("the branch was listed and is not there"))?;
        Ok(Self::at(repository, http, head.sha()))
    }

    /// Every entry `listing` finds, and none where nothing is there.
    async fn entries(&self, listing: Result<Confirming, Error>) -> Result<Vec<Entry>, StoreError> {
        match run(listing.map_err(store_error)?, self.http)
            .await
            .map_err(store_error)?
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
                beside: Vec::new(),
                together: true,
                whole: true,
            })
            .collect())
    }

    /// Each of `kept` that is a sealed record, to be moved with the files it
    /// is kept in. A file that is none is left where it is, and so is a
    /// record whose name is shortened where `seal` did not seal it.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, or a sealed record is half a record.
    pub(super) async fn read(
        &self,
        kept: &[Kept],
        seal: Option<&Seal>,
    ) -> Result<Vec<Moving>, StoreError> {
        let paths: Vec<&str> = kept.iter().map(|one| one.file.as_str()).collect();
        let mut moves = Vec::with_capacity(kept.len());
        for (one, file) in kept.iter().zip(self.files(&paths).await?) {
            let Some(file) = file else {
                continue;
            };
            let revision = file.revision().clone();
            let value = file.into_content();
            if !seal::sealing(&value) {
                continue;
            }
            if !one.whole {
                return Err(half(&one.path));
            }
            let Some((path, value)) = named(seal, &one.path, value) else {
                continue;
            };
            let pair = Pair {
                key: key(&path),
                value,
            };
            let mut moving = Moving::new(pair).kept_in(&one.file, revision.clone());
            if one.together {
                for beside in &one.beside {
                    moving = moving.kept_in(beside, revision.clone());
                }
            } else {
                let beside: Vec<&str> = one.beside.iter().map(String::as_str).collect();
                for (path, file) in beside.iter().zip(self.files(&beside).await?) {
                    let file = file.ok_or_else(|| half(&one.path))?;
                    moving = moving.kept_in(path, file.revision().clone());
                }
            }
            moves.push(moving);
        }
        Ok(moves)
    }

    /// The file at each of `paths`, and none where what is there is no file
    /// or is longer than herald reads, as no record of its is.
    ///
    /// # Errors
    ///
    /// Where the forge does not answer, or a path the branch lists holds
    /// nothing.
    async fn files(&self, paths: &[&str]) -> Result<Vec<Option<File>>, StoreError> {
        let mut files = Vec::with_capacity(paths.len());
        for asked in paths.chunks(MOST_TEXTS) {
            let reading = self
                .repository
                .read_files(&self.at, asked)
                .map_err(store_error)?;
            let read = run(reading, self.http).await.map_err(store_error)?;
            for (path, found) in asked.iter().zip(read) {
                files.push(match found {
                    FileRead::File(file) => Some(file),
                    FileRead::Nothing => {
                        return Err(StoreError::unavailable(format_args!(
                            "{path} is listed on the branch and was not read there"
                        )));
                    }
                    _ => None,
                });
            }
        }
        Ok(files)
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
        let (path, name) = file.path().rsplit_once('/').unwrap_or(("", file.path()));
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
