//! GitHub's, GitLab's and Forgejo's APIs, as much of them as herald's branch
//! stores ask for, each answering as its forge documents: one repository
//! with one branch, whose every commit is kept.
//!
//! A request the model does not read is answered `400` and kept as a stray.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use lunarlight_crypto::{decode_base64, encode_base64};
use lunarlight_forge::Forge;
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_secret::SecretText;
use serde_json::{Value, json};

mod several;

/// The branch the records are kept on.
pub const BRANCH: &str = "herald-state";

/// The files a commit changes, each to what it holds, or to nothing where
/// it is removed.
type Changes = Vec<(String, Option<Vec<u8>>)>;

/// A file on the branch, and the last commit that changed it.
#[derive(Debug, Clone)]
struct File {
    content: Vec<u8>,
    commit: String,
}

type Files = BTreeMap<String, File>;

/// What the repository holds of the branch.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// The branch.
    #[default]
    Branch,
    /// Other branches, and not this one.
    Others,
    /// No commit at all.
    Nothing,
}

/// What the model holds, and how it answers.
#[derive(Debug, Default)]
pub struct State {
    files: Files,
    history: BTreeMap<String, Files>,
    commits: u64,
    /// What the repository holds of the branch.
    pub holds: Holds,
    /// The commit every read of the branch is answered at, on GitHub, where
    /// it answers late.
    pub still: Option<u64>,
    /// How many more commits are made before every write goes unanswered.
    pub commits_left: Option<u64>,
    /// How many more requests are answered before every one goes unanswered.
    pub answers_left: Option<u64>,
    /// How many writes to come are refused as though the branch moved on.
    pub busy: usize,
    /// Whether the token may only read.
    pub reads_only: bool,
    /// The status GitHub's and GitLab's GraphQL APIs refuse the token with.
    pub graphql: Option<u16>,
    /// Whether GitHub says it cut each tree it lists short.
    pub truncated: bool,
    /// The files another writer changes once the next write is asked for.
    pub landing: Option<Changes>,
    /// The files another writer changes as each request whose line or body
    /// holds this text arrives, one change a request, the first first.
    pub landing_at: Option<(String, Vec<Changes>)>,
    /// The status, and the body, each request holding this text is answered
    /// with.
    pub answering: Option<(String, u16, Value)>,
    /// The mode git holds a file at a path by, where it is no plain file.
    pub modes: BTreeMap<String, &'static str>,
    blobs: BTreeMap<String, Vec<u8>>,
    trees: BTreeMap<String, Changes>,
    pending: BTreeMap<String, (String, Option<String>, String)>,
    landed: BTreeMap<String, String>,
    made: u64,
    asked: Vec<String>,
    messages: Vec<String>,
    strays: Vec<String>,
}

/// One repository on one forge.
#[derive(Debug, Clone)]
pub struct Model {
    forge: Forge,
    api: String,
    graphql: String,
    repository: String,
    state: Arc<Mutex<State>>,
}

/// A response of `status` with the JSON `body`.
pub fn answer(status: u16, body: &Value) -> Response {
    let mut headers = Headers::new();
    headers.add("Content-Type", SecretText::plain("application/json"));
    Response::new(status, headers, body.to_string())
}

/// The sha of the blob that holds `content`: the same for the same bytes.
fn blob(content: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    content.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// `written`, each `%` and the two hexadecimal digits after it read as the
/// byte they write.
fn decoded(written: &str) -> String {
    let mut read = Vec::with_capacity(written.len());
    let mut rest = written.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let digits = [rest.next().unwrap(), rest.next().unwrap()];
            let digits = std::str::from_utf8(&digits).unwrap();
            read.push(u8::from_str_radix(digits, 16).unwrap());
        } else {
            read.push(byte);
        }
    }
    String::from_utf8(read).unwrap()
}

fn text(of: &Value, name: &str) -> Option<String> {
    of.get(name).and_then(Value::as_str).map(ToOwned::to_owned)
}

impl Model {
    /// The repository `repository` of `forge`, reached at `api`, with the
    /// branch and nothing on it.
    pub fn new(forge: Forge, api: &str, repository: &str) -> Self {
        let beside = |version: &str| api.strip_suffix(version).map(ToOwned::to_owned);
        Self {
            forge,
            api: api.to_owned(),
            graphql: beside("/v3")
                .or_else(|| beside("/v4"))
                .unwrap_or_else(|| api.to_owned())
                + "/graphql",
            repository: match forge {
                Forge::GitLab => format!("/projects/{}", repository.replace('/', "%2F")),
                Forge::GitHub | Forge::Forgejo => format!("/repos/{repository}"),
            },
            state: Arc::default(),
        }
    }

    /// The same, answering as `change` says from here on.
    pub fn with(self, change: impl FnOnce(&mut State)) -> Self {
        change(&mut self.state());
        self
    }

    /// What the model holds and how it answers.
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `files` on the branch in one commit, as another writer would.
    pub fn put<P: Into<String>, C: Into<Vec<u8>>>(&self, files: impl IntoIterator<Item = (P, C)>) {
        let changes = files
            .into_iter()
            .map(|(path, content)| (path.into(), Some(content.into())))
            .collect();
        self.state().commit(changes);
    }

    /// Each file on the branch, by its path.
    pub fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let state = self.state();
        let held = |(path, file): (&String, &File)| (path.clone(), file.content.clone());
        state.files.iter().map(held).collect()
    }

    /// Each request, as its method and its URL below the API or, for a query
    /// of a GraphQL API, below the host.
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    /// Forgets what it was asked.
    pub fn unasked(&self) {
        self.state().asked.clear();
    }

    /// The message of each commit made through the API.
    pub fn messages(&self) -> Vec<String> {
        self.state().messages.clone()
    }

    /// Each request the model did not read.
    pub fn strays(&self) -> Vec<String> {
        self.state().strays.clone()
    }

    /// What the forge answers `request` with.
    ///
    /// # Errors
    ///
    /// Where it goes unanswered.
    pub fn answered(&self, request: &Request) -> Result<Response, HttpError> {
        let url = request.url.expose().to_string();
        let mut state = self.state();
        let queried = url == self.graphql;
        let below = if queried {
            let host = self.graphql.splitn(4, '/').nth(3).unwrap_or_default();
            format!("/{host}")
        } else {
            url.strip_prefix(self.api.as_str())
                .unwrap_or(&url)
                .to_owned()
        };
        let line = format!("{} {below}", request.method.as_str());
        state.asked.push(line.clone());
        state.land_at(&line, &request.body);
        if state.unanswered(request.method, queried) {
            return Err(HttpError::new(
                UnansweredKind::Broken,
                &request.url,
                "the model does not answer",
            ));
        }
        if let Some((_, status, body)) = state
            .answering
            .as_ref()
            .filter(|(asked, _, _)| line.contains(asked.as_str()))
        {
            return Ok(answer(*status, body));
        }
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let read = if queried {
            state.graphql(self.forge, &self.repository, &body)
        } else {
            below
                .strip_prefix(self.repository.as_str())
                .and_then(|path| state.rest(self.forge, request.method, path, &body))
        };
        Ok(read.unwrap_or_else(|| {
            state.strays.push(line);
            answer(400, &json!({"message": "the model does not read this"}))
        }))
    }
}

impl Http for Model {
    /// The answer, its body read within what the request takes, once the
    /// future that waits for it was told to wait once, so runs beside each
    /// other take turns between a request and the next.
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let most = request.most.unwrap_or(usize::MAX);
        let answer = self.answered(&request).map(|answer| answer.within(most));
        let mut waited = false;
        std::future::poll_fn(|context| {
            if waited {
                return Poll::Ready(());
            }
            waited = true;
            context.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        answer
    }
}

impl State {
    /// Whether the next request goes unanswered: any once its answers are
    /// used up, and one that writes once its commits are.
    fn unanswered(&mut self, method: Method, queried: bool) -> bool {
        if let Some(left) = &mut self.answers_left {
            if *left == 0 {
                return true;
            }
            *left -= 1;
        }
        method != Method::Get && !queried && self.commits_left == Some(0)
    }

    fn head(&self) -> String {
        format!("{:040x}", self.commits)
    }

    /// The commit a read of the branch is answered at.
    fn seen(&self) -> String {
        format!("{:040x}", self.still.unwrap_or(self.commits))
    }

    /// Answers each read of the branch from here on as it is now.
    pub fn stand_still(&mut self) {
        self.still = Some(self.commits);
    }

    /// The files at `reference`: the branch, as late as it is answered, or a
    /// commit.
    fn files_at(&self, reference: &str) -> Option<Files> {
        let commit = if reference == BRANCH {
            if self.holds != Holds::Branch {
                return None;
            }
            self.seen()
        } else {
            reference.to_owned()
        };
        if commit == format!("{:040x}", 0) {
            return Some(Files::new());
        }
        self.history.get(&commit).cloned()
    }

    /// Makes one commit of `changes`, and answers its id.
    /// The change another writer makes as the request `line` with `body`
    /// arrives, where either holds the text that change waits for.
    fn land_at(&mut self, line: &str, body: &[u8]) {
        let body = String::from_utf8_lossy(body);
        let landing = self
            .landing_at
            .as_mut()
            .filter(|(text, changes)| {
                !changes.is_empty()
                    && (line.contains(text.as_str()) || body.contains(text.as_str()))
            })
            .map(|(_, changes)| changes.remove(0));
        if let Some(landing) = landing {
            self.commit(landing);
        }
    }

    fn commit(&mut self, changes: Changes) -> String {
        self.commits += 1;
        self.holds = Holds::Branch;
        let commit = self.head();
        for (path, content) in changes {
            match content {
                Some(content) => {
                    let commit = commit.clone();
                    self.files.insert(path, File { content, commit });
                }
                None => {
                    self.files.remove(&path);
                }
            }
        }
        self.history.insert(commit.clone(), self.files.clone());
        commit
    }

    /// Makes one commit of `changes` a request asks for, saying `message`.
    fn wrote(&mut self, message: String, changes: Changes) -> String {
        self.messages.push(message);
        if let Some(left) = &mut self.commits_left {
            *left = left.saturating_sub(1);
        }
        self.commit(changes)
    }

    /// The refusal of a write before it is read, where there is one: that
    /// of a token that may only read, or of a branch that moved on.
    fn refused(&mut self) -> Option<Response> {
        if let Some(landing) = self.landing.take() {
            self.commit(landing);
        }
        if self.reads_only {
            let body = json!({"message": "Resource not accessible by personal access token"});
            return Some(answer(403, &body));
        }
        self.busy = self.busy.checked_sub(1)?;
        Some(answer(409, &json!({"message": "the branch moved on"})))
    }

    /// The answer to `method` at `path` below the repository.
    fn rest(&mut self, forge: Forge, method: Method, path: &str, body: &Value) -> Option<Response> {
        if method != Method::Get
            && let Some(refused) = self.refused()
        {
            return Some(refused);
        }
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let query: BTreeMap<String, String> = query
            .split('&')
            .filter_map(|field| field.split_once('='))
            .map(|(name, value)| (name.to_owned(), decoded(value)))
            .collect();
        if path.is_empty() {
            let nothing = self.holds == Holds::Nothing;
            return Some(answer(
                200,
                &json!({"id": 1, "empty": nothing, "empty_repo": nothing}),
            ));
        }
        if let Some(name) = path
            .strip_prefix("/branches/")
            .or_else(|| path.strip_prefix("/repository/branches/"))
        {
            return Some(self.branch(forge, &decoded(name)));
        }
        match forge {
            Forge::GitLab => self.gitlab(method, path, &query, body),
            Forge::GitHub | Forge::Forgejo => self.hub(forge, method, path, &query, body),
        }
    }

    fn branch(&self, forge: Forge, name: &str) -> Response {
        if self.holds != Holds::Branch || name != BRANCH {
            return answer(404, &json!({"message": "Branch not found"}));
        }
        let commit = match forge {
            Forge::GitHub => json!({"sha": self.seen(), "commit": {"tree": {"sha": "t"}}}),
            Forge::GitLab | Forge::Forgejo => json!({"id": self.head()}),
        };
        let body = json!({"name": name, "commit": commit, "protected": false});
        answer(200, &body)
    }

    /// GitHub's or Forgejo's answer.
    fn hub(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if method == Method::Get {
            if let Some(tree) = path.strip_prefix("/git/trees/") {
                return Some(self.hub_tree(forge, &decoded(tree), query));
            }
            if let Some(commit) = path.strip_prefix("/git/commits/") {
                let there = self.files_at(commit).is_some();
                return Some(if there {
                    answer(200, &json!({"sha": commit, "tree": {"sha": "t"}}))
                } else {
                    answer(404, &json!({"message": "Not Found"}))
                });
            }
            if let Some(compared) = path.strip_prefix("/compare/") {
                return self.compared(compared);
            }
            if let Some(sha) = path.strip_prefix("/git/blobs/") {
                let held = self
                    .files
                    .values()
                    .find(|file| blob(&file.content) == sha)?;
                return Some(Response::new(200, Headers::new(), held.content.clone()));
            }
            let file = decoded(path.strip_prefix("/contents/")?);
            return Some(self.hub_file(&file, query.get("ref")?));
        }
        if path.starts_with("/git/") {
            return self.git_data(method, path, body);
        }
        if path == "/contents" {
            return self.forgejo_files(body);
        }
        self.hub_write(
            forge,
            method,
            &decoded(path.strip_prefix("/contents/")?),
            body,
        )
    }

    /// GitHub's comparison of the two commits `asked` names, as
    /// `base...head`, by how many each is ahead of the other.
    fn compared(&self, asked: &str) -> Option<Response> {
        let (base, head) = asked.split_once("...")?;
        if self.files_at(base).is_none() || self.files_at(head).is_none() {
            return Some(answer(404, &json!({"message": "Not Found"})));
        }
        let made = |commit| u64::from_str_radix(&self.commit_of(commit), 16).ok();
        let (base, head) = (made(base)?, made(head)?);
        Some(answer(
            200,
            &json!({"ahead_by": head.saturating_sub(base), "behind_by": base.saturating_sub(head)}),
        ))
    }

    fn hub_file(&self, path: &str, reference: &str) -> Response {
        let Some(file) = self
            .files_at(reference)
            .and_then(|files| files.get(path).cloned())
        else {
            return answer(404, &json!({"message": "Not Found"}));
        };
        let link = self.modes.get(path) == Some(&"120000");
        let whole = file.content.len() <= 1_000_000;
        answer(
            200,
            &json!({
                "type": if link { "symlink" } else { "file" },
                "encoding": if whole { "base64" } else { "none" },
                "size": file.content.len(),
                "path": path,
                "content": if whole { encode_base64(&file.content) } else { String::new() },
                "sha": blob(&file.content),
            }),
        )
    }

    /// GitHub's or Forgejo's answer to a write of one file.
    fn hub_write(
        &mut self,
        forge: Forge,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Option<Response> {
        if text(body, "branch")? != BRANCH || self.holds == Holds::Others {
            return Some(answer(404, &json!({"message": "Branch not found"})));
        }
        let content = match text(body, "content") {
            Some(content) => Some(decode_base64(&content)?),
            None => None,
        };
        let held = self.files.get(path).map(|file| blob(&file.content));
        let expected = text(body, "sha");
        let known = match method {
            Method::Put => forge == Forge::GitHub || expected.is_some(),
            Method::Post => forge == Forge::Forgejo && expected.is_none(),
            Method::Delete => expected.is_some() && content.is_none(),
            Method::Get | Method::Patch | Method::Head => false,
        };
        if !known {
            return None;
        }
        if held != expected {
            let status = match (held, expected) {
                (None, Some(_)) => 404,
                (Some(_), None) => 422,
                _ if forge == Forge::GitHub => 409,
                _ => 422,
            };
            let body = json!({"message": "the file is not what the write expects"});
            return Some(answer(status, &body));
        }
        let created = held.is_none();
        let sha = content.as_deref().map(blob);
        let commit = self.wrote(text(body, "message")?, vec![(path.to_owned(), content)]);
        Some(answer(
            if created { 201 } else { 200 },
            &json!({"content": {"path": path, "sha": sha}, "commit": {"sha": commit}}),
        ))
    }

    /// GitHub's or Forgejo's tree: `asked` a reference, or one and a
    /// directory after a colon.
    fn hub_tree(&self, forge: Forge, asked: &str, query: &BTreeMap<String, String>) -> Response {
        let (reference, below) = asked.split_once(':').unwrap_or((asked, ""));
        let Some(entries) = self.tree(reference, below, query.contains_key("recursive")) else {
            return if forge == Forge::Forgejo {
                answer(400, &json!({"message": format!("sha not found [{asked}]")}))
            } else {
                answer(404, &json!({"message": "Not Found"}))
            };
        };
        let from = if below.is_empty() { 0 } else { below.len() + 1 };
        let written: Vec<Value> = entries
            .iter()
            .map(|(path, sha, mode, kind)| {
                json!({"path": &path[from..], "mode": mode, "type": kind, "sha": sha})
            })
            .collect();
        if forge == Forge::GitHub {
            let tree = json!({"sha": "t", "tree": written, "truncated": self.truncated});
            return answer(200, &tree);
        }
        let (page, _) = paged(&written, query);
        let truncated = page.len() < written.len();
        answer(
            200,
            &json!({"sha": "t", "tree": page, "truncated": truncated, "total_count": written.len()}),
        )
    }

    /// GitLab's answer.
    fn gitlab(
        &mut self,
        method: Method,
        path: &str,
        query: &BTreeMap<String, String>,
        body: &Value,
    ) -> Option<Response> {
        if path == "/repository/tree" {
            let below = query.get("path").map_or("", String::as_str);
            let deep = query.contains_key("recursive");
            let Some(entries) = self.tree(query.get("ref")?, below, deep) else {
                return Some(answer(404, &json!({"message": "404 Tree Not Found"})));
            };
            let written: Vec<Value> = entries
                .iter()
                .map(|(path, sha, mode, kind)| {
                    let name = path.rsplit('/').next();
                    json!({"id": sha, "name": name, "type": kind, "path": path, "mode": mode})
                })
                .collect();
            return Some(answer(200, &Value::Array(paged(&written, query).0)));
        }
        if path == "/repository/commits" && method == Method::Post {
            return self.gitlab_commit(body);
        }
        let path = decoded(path.strip_prefix("/repository/files/")?);
        let Some(file) = self
            .files_at(query.get("ref")?)
            .and_then(|files| files.get(&path).cloned())
        else {
            return Some(answer(404, &json!({"message": "404 File Not Found"})));
        };
        Some(answer(
            200,
            &json!({
                "file_path": path,
                "size": file.content.len(),
                "encoding": "base64",
                "content": encode_base64(&file.content),
                "blob_id": blob(&file.content),
                "last_commit_id": file.commit,
            }),
        ))
    }

    /// Every entry below `below` at `reference`, or of that directory alone
    /// where `deep` does not say: its path, its sha, its mode and its type.
    /// Nothing where `below` is no directory there.
    fn tree(&self, reference: &str, below: &str, deep: bool) -> Option<Vec<Listed>> {
        let files = self.files_at(reference)?;
        let prefix = if below.is_empty() {
            String::new()
        } else {
            format!("{below}/")
        };
        let mut entries = BTreeSet::new();
        for (path, file) in &files {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            let slashes = rest.match_indices('/').map(|(at, _)| at);
            for (depth, at) in slashes.clone().enumerate() {
                if deep || depth == 0 {
                    let directory = format!("{prefix}{}", &rest[..at]);
                    let sha = blob(directory.as_bytes());
                    entries.insert((directory, sha, "040000", "tree"));
                }
            }
            if deep || slashes.count() == 0 {
                let mode = self.modes.get(path).copied().unwrap_or("100644");
                entries.insert((path.clone(), blob(&file.content), mode, "blob"));
            }
        }
        let there = below.is_empty() || !entries.is_empty();
        there.then(|| entries.into_iter().collect())
    }
}

/// An entry of a tree: its path, its sha, its mode and its type.
type Listed = (String, String, &'static str, &'static str);

/// The page `query` asks for of `entries`, and whether there are more.
fn paged(entries: &[Value], query: &BTreeMap<String, String>) -> (Vec<Value>, bool) {
    let asked = |names: [&str; 2], or: usize| {
        let found = names.iter().find_map(|name| query.get(*name));
        found.map_or(or, |number| number.parse().unwrap())
    };
    let size = asked(["per_page", "limit"], 100);
    let from = (asked(["page", "page"], 1) - 1) * size;
    let page = entries.iter().skip(from).take(size).cloned().collect();
    (page, entries.len() > from + size)
}
