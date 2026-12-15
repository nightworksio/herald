use std::sync::atomic::Ordering;
use std::sync::{MutexGuard, PoisonError};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use herald_core::status;
use herald_ports::{Answered as _, Answering as _, StoreError};
use herald_records::{Blob, RecordBackend, Wrote};
use herald_wire::github::{self, GITHUB};
use lunarlight_http::{Http, Method, Request, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::store::{BranchRecords, GitBranch};
use crate::written::Written;

/// What a file is, among a tree's entries.
const BLOB: &str = "blob";
/// What the branch's first commit holds, so the branch has a tree.
const README: &str = "herald keeps its records on this branch, one file per record.\n";

#[derive(Deserialize)]
struct Content {
    sha: String,
    content: String,
}

/// A directory's tree, as the Git Trees API answers it.
#[derive(Deserialize)]
struct Tree {
    tree: Vec<Listed>,
    truncated: bool,
}

#[derive(Deserialize)]
struct Listed {
    path: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct Made {
    sha: String,
}

#[derive(Deserialize)]
struct Committed {
    commit: Made,
}

impl GitBranch {
    fn request(&self, method: Method, path: &str) -> Request {
        github::request(
            method,
            format!("{}/repos/{}{path}", self.api, self.repository),
            self.token.clone(),
        )
    }

    fn contents(&self, method: Method, path: &str) -> Request {
        self.request(method, &format!("/contents/{path}"))
    }

    async fn send<H: Http + ?Sized>(
        &self,
        http: &H,
        request: Request,
    ) -> Result<Response, StoreError> {
        http.answer(request).await.map_err(StoreError::unavailable)
    }

    async fn made<H: Http + ?Sized>(
        &self,
        http: &H,
        path: &str,
        body: &Value,
    ) -> Result<Response, StoreError> {
        let request = self.request(Method::Post, path).body(body.to_string());
        self.send(http, request).await
    }

    async fn sha<H: Http + ?Sized>(
        &self,
        http: &H,
        path: &str,
        body: &Value,
    ) -> Result<String, StoreError> {
        let response = self.made(http, path, body).await?;
        if !response.succeeded() {
            return Err(StoreError::answered(GITHUB, response.status));
        }
        let made: Made = serde_json::from_slice(response.whole())
            .map_err(|error| StoreError::unreadable(path, error))?;
        Ok(made.sha)
    }

    /// Whether the branch is there, as GitHub's Git references API reads
    /// it.
    async fn branched<H: Http + ?Sized>(&self, http: &H) -> Result<bool, StoreError> {
        let request = self.request(Method::Get, &format!("/git/ref/heads/{}", self.branch));
        let response = self.send(http, request).await?;
        match response.status {
            status::OK => Ok(true),
            status::NOT_FOUND => Ok(false),
            _ => Err(StoreError::answered(GITHUB, response.status)),
        }
    }

    /// Makes the branch where it is not there, from a commit of its own
    /// with no parent, so none of the repository's files or workflows ride
    /// on it. GitHub refuses a reference that exists, so of two runs making
    /// it one names it and the other writes on that one's branch.
    async fn branch_made<H: Http + ?Sized>(&self, http: &H) -> Result<(), StoreError> {
        if self.branched(http).await? {
            return Ok(());
        }
        let tree = json!({
            "tree": [{ "path": "README.md", "mode": "100644", "type": "blob", "content": README }]
        });
        let tree = self.sha(http, "/git/trees", &tree).await?;
        let commit = json!({ "message": "herald: the state branch", "tree": tree, "parents": [] });
        let commit = self.sha(http, "/git/commits", &commit).await?;
        let reference = json!({ "ref": format!("refs/heads/{}", self.branch), "sha": commit });
        let response = self.made(http, "/git/refs", &reference).await?;
        if response.succeeded()
            || (response.status == status::UNPROCESSABLE && self.branched(http).await?)
        {
            Ok(())
        } else {
            Err(StoreError::answered(GITHUB, response.status))
        }
    }
}

impl<H> BranchRecords<H> {
    fn written(&self) -> MutexGuard<'_, Written> {
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn committed(
        &self,
        path: &str,
        answered: Result<Response, StoreError>,
    ) -> Result<Response, StoreError> {
        let commit = answered
            .as_ref()
            .ok()
            .filter(|response| response.succeeded())
            .and_then(|response| serde_json::from_slice::<Committed>(response.whole()).ok())
            .map(|committed| committed.commit.sha);
        self.written().wrote(path, commit);
        answered
    }
}

impl<H: Http> RecordBackend for BranchRecords<H> {
    fn one_at_a_time(&self) -> bool {
        true
    }

    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        let branch = &self.branch;
        let reference = self.written().read_at(path);
        let reference = reference.as_deref().unwrap_or(&branch.branch);
        let request = branch.contents(Method::Get, &format!("{path}?ref={reference}"));
        let response = branch.send(&self.http, request).await?;
        if response.status == status::NOT_FOUND {
            return Ok(None);
        }
        if response.status != status::OK {
            return Err(StoreError::answered(GITHUB, response.status));
        }
        let content: Content = serde_json::from_slice(response.whole())
            .map_err(|error| StoreError::unreadable(path, error))?;
        let bytes = STANDARD
            .decode(content.content.replace('\n', ""))
            .map_err(|error| StoreError::unreadable(path, error))?;
        Ok(Some(Blob {
            token: content.sha,
            bytes,
        }))
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let branch = &self.branch;
        let reference = self.written().listed_at(directory);
        let reference = reference.as_deref().unwrap_or(&branch.branch);
        let request = branch.request(Method::Get, &format!("/git/trees/{reference}:{directory}"));
        let response = branch.send(&self.http, request).await?;
        if response.status == status::NOT_FOUND {
            return Ok(Vec::new());
        }
        if response.status != status::OK {
            return Err(StoreError::answered(GITHUB, response.status));
        }
        let tree: Tree = serde_json::from_slice(response.whole())
            .map_err(|error| StoreError::unreadable(directory, error))?;
        if tree.truncated {
            return Err(StoreError::unavailable(format_args!(
                "GitHub listed {directory} only in part"
            )));
        }
        Ok(tree
            .tree
            .into_iter()
            .filter(|listed| listed.kind == BLOB)
            .map(|listed| format!("{directory}/{}", listed.path))
            .collect())
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let branch = &self.branch;
        let mut body = json!({
            "message": format!("herald: {path}"),
            "content": STANDARD.encode(bytes),
            "branch": branch.branch,
        });
        if let (Some(sha), Value::Object(fields)) = (replacing, &mut body) {
            fields.insert("sha".to_owned(), json!(sha));
        }
        if !self.branched.load(Ordering::Relaxed) {
            branch.branch_made(&self.http).await?;
            self.branched.store(true, Ordering::Relaxed);
        }
        let put = branch.contents(Method::Put, path).body(body.to_string());
        let response = self.committed(path, branch.send(&self.http, put).await)?;
        match response.status {
            _ if response.succeeded() => Ok(Wrote::Written),
            status::CONFLICT | status::UNPROCESSABLE => Ok(Wrote::Conflict),
            _ => Err(StoreError::answered(GITHUB, response.status)),
        }
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        let branch = &self.branch;
        let body = json!({
            "message": format!("herald: {path}"),
            "sha": replacing,
            "branch": branch.branch,
        });
        let request = branch.contents(Method::Delete, path).body(body.to_string());
        let response = self.committed(path, branch.send(&self.http, request).await)?;
        match response.status {
            status::OK | status::NOT_FOUND => Ok(Wrote::Written),
            status::CONFLICT | status::UNPROCESSABLE => Ok(Wrote::Conflict),
            _ => Err(StoreError::answered(GITHUB, response.status)),
        }
    }
}
