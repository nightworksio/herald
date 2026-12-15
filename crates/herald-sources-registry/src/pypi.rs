//! PyPI, and any Python package index serving the JSON form of the Simple
//! repository API (PEP 691) at version 1.1 or a later 1.x, which names a
//! project's versions and each file's upload time (PEP 700) (ADR-0123).

use std::collections::BTreeMap;

use herald_kinds::{Call, Host, Job, Permit, UNDOCUMENTED, When};
use herald_ports::Outbound;
use herald_wire::{SourceError, read};
use jiff::Timestamp;
use lunarlight_http::Method;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::package::{Api, RegistryVersion};

pub(crate) const API: Api = Api {
    url: "https://pypi.org/simple",
    limit: Outbound::BODY,
    versions: "the index's project page",
};

/// The media type of the Simple API's JSON form, version 1.
pub(crate) const SIMPLE_JSON: &str = "application/vnd.pypi.simple.v1+json";

/// The Simple API's major version herald reads.
const MAJOR: &str = "1";

/// The least minor version of [`MAJOR`] that names versions and upload
/// times (PEP 700).
const LEAST_MINOR: u32 = 1;

/// What a distribution's file name ends in, the longest of a kind first.
const EXTENSIONS: [&str; 12] = [
    ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar", ".tgz", ".tbz", ".zip", ".whl", ".egg",
    ".exe", ".msi",
];

/// A project's page; everything else in it is skipped as it is read.
#[derive(Deserialize)]
struct Project {
    meta: Meta,
    versions: Option<Vec<String>>,
    files: Vec<File>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "api-version")]
    api_version: String,
}

#[derive(Deserialize)]
struct File {
    filename: String,
    #[serde(rename = "upload-time")]
    upload_time: Option<Timestamp>,
    #[serde(default)]
    yanked: Yanked,
}

/// Whether a file is yanked: a flag, or the reason it was, which herald
/// does not read (PEP 592).
#[derive(Deserialize)]
#[serde(untagged)]
enum Yanked {
    Flag(bool),
    Reason(IgnoredAny),
}

impl Default for Yanked {
    fn default() -> Self {
        Self::Flag(false)
    }
}

impl Yanked {
    const fn is_yanked(&self) -> bool {
        match self {
            Self::Flag(yanked) => *yanked,
            Self::Reason(_) => true,
        }
    }
}

/// `name` as PEP 503 normalises a project's name: lowercase, each run of
/// `-`, `_` and `.` one `-`.
pub(crate) fn normalized(name: &str) -> String {
    let mut normal = String::with_capacity(name.len());
    let mut parted = false;
    for character in name.chars() {
        if matches!(character, '-' | '_' | '.') {
            parted = true;
            continue;
        }
        if parted && !normal.is_empty() {
            normal.push('-');
        }
        parted = false;
        normal.push(character.to_ascii_lowercase());
    }
    normal
}

/// Whether `name` is a project's name as PEP 508 writes one: letters,
/// digits, `.`, `_` and `-`, beginning and ending with a letter or digit.
pub(crate) fn writes(name: &str) -> bool {
    herald_core::path_of_names(name, 1..=1)
        && name.starts_with(|character: char| character.is_ascii_alphanumeric())
        && name.ends_with(|character: char| character.is_ascii_alphanumeric())
}

pub(crate) fn path(name: &str) -> String {
    format!("/{}/", normalized(name))
}

pub(crate) fn page(name: &str, version: &str) -> String {
    format!("https://pypi.org/project/{}/{version}/", normalized(name))
}

/// Whether `api_version` is one herald reads: [`MAJOR`], at least
/// [`LEAST_MINOR`].
fn reads(api_version: &str) -> bool {
    api_version.split_once('.').is_some_and(|(major, minor)| {
        major == MAJOR && minor.parse::<u32>().is_ok_and(|minor| minor >= LEAST_MINOR)
    })
}

/// The version of `versions` that the file `filename` is of, where its
/// name ends in a known extension and holds one after a `-`.
fn version_of<'a>(filename: &str, versions: &BTreeMap<String, &'a str>) -> Option<&'a str> {
    let lower = filename.to_ascii_lowercase();
    let stem = EXTENSIONS
        .iter()
        .find_map(|extension| lower.strip_suffix(extension))?;
    stem.match_indices('-').find_map(|(start, _)| {
        let rest = &stem[start + 1..];
        rest.match_indices('-')
            .map(|(end, _)| end)
            .chain([rest.len()])
            .find_map(|end| versions.get(&rest[..end]).copied())
    })
}

/// Each version with a file not yanked, published when its first such
/// file was uploaded; a version every file of which is yanked, or that
/// has none, is not found.
pub(crate) fn found(
    api: &Api,
    limit: usize,
    body: &[u8],
) -> Result<Vec<RegistryVersion>, SourceError> {
    let project: Project = read(api.versions, limit, body)?;
    let unreadable = |reason: String| SourceError::Unreadable {
        what: api.versions,
        reason,
    };
    let api_version = &project.meta.api_version;
    let versions = project
        .versions
        .as_ref()
        .filter(|_| reads(api_version))
        .ok_or_else(|| {
            unreadable(format!(
                "it is Simple API {api_version}, and herald reads {MAJOR}.{LEAST_MINOR} or a later {MAJOR}.x, which names a project's versions and each file's upload time (PEP 700)"
            ))
        })?;
    let named: BTreeMap<String, &str> = versions
        .iter()
        .map(|version| (version.to_ascii_lowercase(), version.as_str()))
        .collect();
    let mut first: BTreeMap<&str, Timestamp> = BTreeMap::new();
    for file in project.files.iter().filter(|file| !file.yanked.is_yanked()) {
        let Some(version) = version_of(&file.filename, &named) else {
            continue;
        };
        let uploaded = file.upload_time.ok_or_else(|| {
            unreadable(format!(
                "it gives {} no upload-time, which herald reads as when its version was published (PEP 700)",
                file.filename
            ))
        })?;
        first
            .entry(version)
            .and_modify(|published| *published = (*published).min(uploaded))
            .or_insert(uploaded);
    }
    Ok(first
        .into_iter()
        .map(|(version, published)| RegistryVersion {
            version: version.to_owned(),
            published,
        })
        .collect())
}

/// What a PyPI source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read a project's versions",
        platform_permission: &[],
        why: "PyPI serves every project's page of the Simple API with no credential",
        documented: &["https://docs.pypi.org/api/index-api/"],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[PROJECT],
    },
    Permit {
        feature: "read a project's versions on a private index",
        platform_permission: &[UNDOCUMENTED],
        why: "a private index serving the Simple API takes the username and token it issues as HTTP Basic, under a permission each index names its own way",
        documented: &[
            "https://packaging.python.org/en/latest/specifications/simple-repository-api/",
        ],
        when: When::All(&[When::Set("package"), When::Set("token")]),
        job: Job::Apart,
        calls: &[PROJECT],
    },
];

/// A project's page of the Simple API.
const PROJECT: Call = Call {
    method: Method::Get,
    path: "/simple/{}/",
};

/// The hosts a PyPI source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://pypi.org/simple}",
    when: When::Always,
}];

/// What a PyPI source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`username` and `token`, where set, as HTTP Basic",
    "`Accept: application/vnd.pypi.simple.v1+json` and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];

#[cfg(test)]
mod tests;
