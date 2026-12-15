use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use herald_core::{media, status, unreserved};
use herald_ports::{Answered as _, Answering as _, StoreError};
use herald_records::{Blob, RecordBackend, Wrote};
use herald_wire::gitlab::{self, GITLAB};
use lunarlight_http::{Http, Method, Response};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::store::{BranchRecords, GitLabBranch};

/// What a file is, among a tree's entries.
const BLOB: &str = "blob";
/// What a directory is, among a tree's entries.
const TREE: &str = "tree";
/// The file whose presence says a record is there.
const BORN: &str = "born";
/// How many entries of a tree one page asks for: the most GitLab's REST
/// API answers a page.
const PER_PAGE: usize = 100;
/// The most entries one directory may hold and still be listed: as many
/// as GitLab.com's Free plan lists within its burst of 100 API requests a
/// minute.
pub(crate) const MOST_LISTED: usize = 10_000;

/// An entry of a tree, as the repository tree API answers it.
#[derive(Deserialize)]
struct Listed {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

/// A record's directory, as the branch holds it.
struct Held {
    born: bool,
    versions: Vec<(u64, String)>,
}

impl Held {
    /// The directory `entries` make.
    fn of(entries: Vec<Listed>) -> Self {
        let mut held = Self {
            born: false,
            versions: Vec::new(),
        };
        for entry in entries.into_iter().filter(|entry| entry.kind == BLOB) {
            if entry.name == BORN {
                held.born = true;
            } else if let Some(version) = version(&entry.name) {
                held.versions.push((version, entry.id));
            }
        }
        held
    }

    /// Whether it holds the file of `version`.
    fn holds(&self, version: u64) -> bool {
        self.versions.iter().any(|(held, _)| *held == version)
    }
}

/// The version a file named `name` holds, where its name is one written
/// as herald writes it.
fn version(name: &str) -> Option<u64> {
    name.parse()
        .ok()
        .filter(|version: &u64| *version > 0 && version.to_string() == name)
}

/// The action creating the file `path` with `bytes`.
fn create(path: &str, bytes: &[u8]) -> Value {
    json!({ "action": "create", "file_path": path, "content": STANDARD.encode(bytes), "encoding": "base64" })
}

/// The action deleting the file `path`.
fn delete(path: &str) -> Value {
    json!({ "action": "delete", "file_path": path })
}

/// The version a write names to replace, as the token a read gave it.
fn replaced(path: &str, token: &str) -> Result<u64, StoreError> {
    version(token)
        .ok_or_else(|| StoreError::unreadable(path, format_args!("{token} names no version of it")))
}

impl GitLabBranch {
    /// The URL of `path` under the project's API.
    fn url(&self, path: &str) -> String {
        format!(
            "{}/projects/{}{path}",
            self.api,
            unreserved(&self.repository)
        )
    }

    /// What GitLab answers `method` on the project's `path`, carrying the
    /// JSON `body` where there is one.
    async fn call<H: Http + ?Sized>(
        &self,
        http: &H,
        (method, path): (Method, &str),
        body: Option<&Value>,
    ) -> Result<Response, StoreError> {
        let request = gitlab::request(method, self.url(path), self.token.clone());
        let request = match body {
            Some(body) => request
                .header("Content-Type", SecretText::plain(media::JSON))
                .body(body.to_string()),
            None => request,
        };
        http.answer(request).await.map_err(StoreError::unavailable)
    }

    /// Every entry of the directory `path` at the branch's head, read a
    /// page at a time; none where the branch holds no such directory.
    async fn entries<H: Http + ?Sized>(
        &self,
        http: &H,
        path: &str,
    ) -> Result<Option<Vec<Listed>>, StoreError> {
        let mut entries = Vec::new();
        let mut next: Option<String> = None;
        loop {
            let page = next
                .as_ref()
                .map(|token| format!("&page_token={token}"))
                .unwrap_or_default();
            let asked = format!(
                "/repository/tree?path={}&ref={}&per_page={PER_PAGE}&pagination=keyset{page}",
                unreserved(path),
                unreserved(&self.branch)
            );
            let response = self.call(http, (Method::Get, &asked), None).await?;
            if response.status == status::NOT_FOUND {
                return Ok(None);
            }
            if response.status != status::OK {
                return Err(StoreError::answered(GITLAB, response.status));
            }
            let listed: Vec<Listed> = serde_json::from_slice(response.whole()).map_err(|error| {
                StoreError::unreadable(
                    path,
                    format_args!(
                        "GitLab answered a tree listing herald cannot read, at line {} column {}",
                        error.line(),
                        error.column()
                    ),
                )
            })?;
            entries.extend(listed);
            if entries.len() > MOST_LISTED {
                return Err(StoreError::unavailable(format_args!(
                    "{path} holds more than the {MOST_LISTED} entries herald lists on GitLab"
                )));
            }
            next =
                gitlab::next_page(&response, &self.url(&asked)).map_err(StoreError::unavailable)?;
            if next.is_none() {
                break;
            }
        }
        Ok(Some(entries))
    }

    /// The record directory `path` at the branch's head.
    async fn held<H: Http + ?Sized>(&self, http: &H, path: &str) -> Result<Held, StoreError> {
        Ok(Held::of(
            self.entries(http, path).await?.unwrap_or_default(),
        ))
    }

    /// Whether the branch is there.
    async fn branched<H: Http + ?Sized>(&self, http: &H) -> Result<bool, StoreError> {
        let path = format!("/repository/branches/{}", unreserved(&self.branch));
        let response = self.call(http, (Method::Get, &path), None).await?;
        match response.status {
            status::OK => Ok(true),
            status::NOT_FOUND => Ok(false),
            status => Err(StoreError::answered(GITLAB, status)),
        }
    }

    /// The commit of `actions` on the branch, for the record `path`: what
    /// GitLab answered.
    async fn commit<H: Http + ?Sized>(
        &self,
        http: &H,
        path: &str,
        actions: [Value; 2],
    ) -> Result<Response, StoreError> {
        let body = json!({
            "branch": self.branch,
            "commit_message": format!("herald: {path}"),
            "actions": actions,
            "stats": false,
        });
        self.call(http, (Method::Post, "/repository/commits"), Some(&body))
            .await
    }

    /// Why a write found neither the project nor its branch.
    fn unbranched(&self) -> StoreError {
        StoreError::unavailable(format_args!(
            "GitLab found no project {repository} with a branch {branch}; make the branch once, with no history, such as with `git switch --orphan {branch} && git commit --allow-empty -m \"herald: the state branch\" && git push origin {branch}`",
            repository = self.repository,
            branch = self.branch
        ))
    }
}

impl<H: Http> RecordBackend for BranchRecords<H> {
    fn one_at_a_time(&self) -> bool {
        true
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        let branch = &self.branch;
        let held = branch.held(&self.http, path).await?;
        let newest = held.versions.iter().max_by_key(|(version, _)| *version);
        let (version, id) = match (held.born, newest) {
            (false, None) => return Ok(None),
            (true, Some(newest)) => newest,
            (true, None) => {
                return Err(StoreError::unreadable(
                    path,
                    "GitLab holds its born file and no version of it",
                ));
            }
            (false, Some(_)) => {
                return Err(StoreError::unreadable(
                    path,
                    "GitLab holds versions of it and no born file",
                ));
            }
        };
        let raw = format!("/repository/blobs/{}/raw", unreserved(id));
        let response = branch.call(&self.http, (Method::Get, &raw), None).await?;
        if response.status != status::OK {
            return Err(StoreError::answered(GITLAB, response.status));
        }
        Ok(Some(Blob {
            token: version.to_string(),
            bytes: response.body.unwrap_or_default(),
        }))
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let entries = self
            .branch
            .entries(&self.http, directory)
            .await?
            .unwrap_or_default();
        Ok(entries
            .into_iter()
            .filter(|entry| entry.kind == TREE)
            .map(|entry| format!("{directory}/{}", entry.name))
            .collect())
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let branch = &self.branch;
        let replaced = replacing.map(|token| replaced(path, token)).transpose()?;
        let actions = match replaced {
            None => [
                create(&format!("{path}/{BORN}"), b""),
                create(&format!("{path}/1"), bytes),
            ],
            Some(version) => [
                create(&format!("{path}/{}", version + 1), bytes),
                delete(&format!("{path}/{version}")),
            ],
        };
        let response = branch.commit(&self.http, path, actions).await?;
        match (replaced, response.status) {
            _ if response.succeeded() => return Ok(Wrote::Written),
            (None, status::NOT_FOUND) => return Err(branch.unbranched()),
            (_, status::BAD_REQUEST) => {}
            (_, status) => return Err(StoreError::answered(GITLAB, status)),
        }
        let held = branch.held(&self.http, path).await?;
        match replaced {
            None if held.born => Ok(Wrote::Conflict),
            Some(version) if !held.holds(version) => Ok(Wrote::Conflict),
            None if !branch.branched(&self.http).await? => Err(branch.unbranched()),
            _ => Err(StoreError::answered(GITLAB, response.status)),
        }
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        let branch = &self.branch;
        let version = replaced(path, replacing)?;
        let actions = [
            delete(&format!("{path}/{version}")),
            delete(&format!("{path}/{BORN}")),
        ];
        let response = branch.commit(&self.http, path, actions).await?;
        if response.succeeded() {
            return Ok(Wrote::Written);
        }
        if response.status != status::BAD_REQUEST {
            return Err(StoreError::answered(GITLAB, response.status));
        }
        let held = branch.held(&self.http, path).await?;
        match (held.born, held.holds(version)) {
            (false, _) => Ok(Wrote::Written),
            (true, false) => Ok(Wrote::Conflict),
            (true, true) => Err(StoreError::answered(GITLAB, response.status)),
        }
    }
}
