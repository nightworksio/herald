//! What the model answers of the APIs that read or write several files at
//! once: GitHub's and GitLab's GraphQL APIs, GitHub's Git data API, GitLab's
//! commits API and Forgejo's API of changed files.

use lunarlight_crypto::decode_base64;
use lunarlight_forge::Forge;
use lunarlight_http::{Method, Response};
use serde_json::{Map, Value, json};

use super::{BRANCH, Changes, Holds, State, answer, blob, text};

/// The node id GitHub's GraphQL API names the repository by.
const NODE: &str = "R_1";

/// The longest text of a file GitHub's GraphQL API answers whole here.
const MOST_TEXT: usize = 512_000;

impl State {
    /// GitHub's or GitLab's answer to `body`, a query or a mutation of its
    /// GraphQL API.
    pub(super) fn graphql(
        &mut self,
        forge: Forge,
        repository: &str,
        body: &Value,
    ) -> Option<Response> {
        if let Some(status) = self.graphql {
            let refused = json!({"message": "Resource not accessible by integration"});
            return Some(answer(status, &refused));
        }
        let query = text(body, "query")?;
        let variables = body.get("variables")?;
        let named = |name: &str| text(variables, name);
        if let Some(input) = variables.get("input") {
            return self.mutated(&query, input);
        }
        let read = |state: &Self, reference: &str, path: &str| {
            let files = state.files_at(reference)?;
            let content = files.get(path)?.content.clone();
            let size = content.len();
            Some((String::from_utf8(content).ok(), size))
        };
        let data = match forge {
            Forge::GitHub if named("ref").is_some() => self.graphed_head(&query, variables)?,
            Forge::GitHub => {
                let name = format!("/repos/{}/{}", named("owner")?, named("name")?);
                if name != repository {
                    return None;
                }
                let mut blobs = Map::new();
                for alias in (0..).map(|at| format!("f{at}")) {
                    let Some(expression) = named(&alias) else {
                        break;
                    };
                    let (reference, path) = expression.split_once(':')?;
                    let node = read(self, reference, path).map(|(text, size)| {
                        let (binary, cut) = (text.is_none(), size > MOST_TEXT);
                        let text = text.filter(|_| !cut);
                        json!({"isBinary": binary, "text": text, "isTruncated": cut, "byteSize": size})
                    });
                    blobs.insert(alias, node.unwrap_or(Value::Null));
                }
                json!({ "repository": blobs })
            }
            Forge::GitLab => {
                let reference = named("ref")?;
                let nodes: Vec<Value> = variables
                    .get("paths")?
                    .as_array()?
                    .iter()
                    .filter_map(|path| {
                        let path = path.as_str()?;
                        let (text, size) = read(self, &reference, path)?;
                        Some(json!({"path": path, "rawTextBlob": text, "size": size.to_string()}))
                    })
                    .collect();
                json!({"project": {"repository": {"blobs": {"nodes": nodes}}}})
            }
            Forge::Forgejo => return None,
        };
        Some(answer(200, &json!({ "data": data })))
    }

    /// The branch's head, as late as it is answered, and each file asked for
    /// at it.
    fn graphed_head(&self, query: &str, variables: &Value) -> Option<Value> {
        if text(variables, "ref")? != format!("refs/heads/{BRANCH}") {
            return None;
        }
        let mut target = Map::new();
        target.insert("oid".to_owned(), self.seen().into());
        let files = self.files_at(BRANCH);
        for at in 0.. {
            let Some(path) = text(variables, &format!("p{at}")) else {
                break;
            };
            let file = files.as_ref().and_then(|files| files.get(&path));
            let entry = file
                .map(|file| json!({"type": "blob", "mode": 0o100_644, "oid": blob(&file.content)}));
            target.insert(format!("f{at}"), entry.unwrap_or(Value::Null));
        }
        let head = (self.holds == Holds::Branch).then(|| json!({ "target": target }));
        let mut repository = json!({ "ref": head });
        if query.contains("{ id ref(") {
            repository["id"] = NODE.into();
        }
        Some(json!({ "repository": repository }))
    }

    /// GitHub's answer to the mutation `query` of `input`: a commit of many
    /// files made on the branch, or the branch moved to a commit, each only
    /// from the head it names.
    fn mutated(&mut self, query: &str, input: &Value) -> Option<Response> {
        let failed = |kind: &str, message: &str| {
            let error = json!({"type": kind, "message": message});
            answer(200, &json!({"data": null, "errors": [error]}))
        };
        if self.commits_left == Some(0) {
            return Some(answer(503, &json!({"message": "Service Unavailable"})));
        }
        if let Some(refused) = self.refused() {
            return Some(if refused.status == 403 {
                failed(
                    "FORBIDDEN",
                    "Resource not accessible by personal access token",
                )
            } else {
                failed("STALE_DATA", "the branch moved on")
            });
        }
        if query.contains("updateRefs(") {
            let [update] = input.get("refUpdates")?.as_array()?.as_slice() else {
                return None;
            };
            let before = self.commit_of(&text(update, "beforeOid")?);
            let moved = before == self.head() && self.moved_to(&text(update, "afterOid")?)?;
            let done = json!({"data": {"updateRefs": {"clientMutationId": null}}});
            return Some(if moved {
                answer(200, &done)
            } else {
                failed("UNPROCESSABLE", "the branch moved on")
            });
        }
        if text(input.get("branch")?, "branchName")? != BRANCH {
            return None;
        }
        if text(input, "expectedHeadOid")? != self.head() {
            return Some(failed("STALE_DATA", "the branch moved on"));
        }
        let mut changes = Changes::new();
        for file in input.pointer("/fileChanges/additions")?.as_array()? {
            let content = decode_base64(&text(file, "contents")?)?;
            changes.push((text(file, "path")?, Some(content)));
        }
        for file in input.pointer("/fileChanges/deletions")?.as_array()? {
            changes.push((text(file, "path")?, None));
        }
        let commit = self.wrote(text(input.get("message")?, "headline")?, changes);
        let made = json!({"createCommitOnBranch": {"commit": {"oid": commit}}});
        Some(answer(200, &json!({ "data": made })))
    }

    /// The commit of the branch `sha` is, where GitHub's Git data API made
    /// it by a sha of its own.
    pub(super) fn commit_of(&self, sha: &str) -> String {
        self.landed
            .get(sha)
            .cloned()
            .unwrap_or_else(|| sha.to_owned())
    }

    /// GitHub's answer to a step of a commit made through its Git data API.
    pub(super) fn git_data(
        &mut self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Option<Response> {
        let made = |sha: &str| Some(answer(201, &json!({ "sha": sha })));
        if self.holds == Holds::Nothing {
            let empty = json!({"message": "Git Repository is empty."});
            return Some(answer(409, &empty));
        }
        match (method, path) {
            (Method::Post, "/git/blobs") => {
                if text(body, "encoding")? != "base64" {
                    return None;
                }
                let content = decode_base64(&text(body, "content")?)?;
                let sha = blob(&content);
                self.blobs.insert(sha.clone(), content);
                made(&sha)
            }
            (Method::Post, "/git/trees") => {
                let mut changes = Changes::new();
                for entry in body.get("tree")?.as_array()? {
                    let content = match entry.get("sha")? {
                        Value::Null => None,
                        sha => Some(self.blobs.get(sha.as_str()?)?.clone()),
                    };
                    changes.push((text(entry, "path")?, content));
                }
                self.made += 1;
                let sha = format!("tree-{}", self.made);
                self.trees.insert(sha.clone(), changes);
                made(&sha)
            }
            (Method::Post, "/git/commits") => {
                let tree = text(body, "tree").filter(|tree| self.trees.contains_key(tree))?;
                let parents = body.get("parents")?.as_array()?;
                let parent = parents.first().and_then(Value::as_str);
                self.made += 1;
                let sha = format!("{:040x}", u64::MAX - self.made);
                let commit = (tree, parent.map(ToOwned::to_owned), text(body, "message")?);
                self.pending.insert(sha.clone(), commit);
                made(&sha)
            }
            (Method::Patch, path) if path == format!("/git/refs/heads/{BRANCH}") => {
                let sha = text(body, "sha")?;
                Some(if self.moved_to(&sha)? {
                    answer(200, &json!({"object": {"sha": sha}}))
                } else {
                    answer(422, &json!({"message": "Update is not a fast forward"}))
                })
            }
            (Method::Post, "/git/refs") => {
                if text(body, "ref")? != format!("refs/heads/{BRANCH}") {
                    return None;
                }
                if self.holds == Holds::Branch {
                    let there = json!({"message": "Reference already exists"});
                    return Some(answer(422, &there));
                }
                let sha = text(body, "sha")?;
                self.lands(&sha)?;
                Some(answer(201, &json!({"object": {"sha": sha}})))
            }
            _ => None,
        }
    }

    /// Whether the branch is moved on to the commit `sha`: only from that
    /// commit's parent.
    fn moved_to(&mut self, sha: &str) -> Option<bool> {
        let parent = self.pending.get(sha)?.1.clone()?;
        if self.commit_of(&parent) != self.head() {
            return Some(false);
        }
        self.lands(sha)?;
        Some(true)
    }

    /// Makes the commit `sha` the branch's.
    fn lands(&mut self, sha: &str) -> Option<()> {
        let (tree, _, message) = self.pending.remove(sha)?;
        let changes = self.trees.remove(&tree)?;
        let commit = self.wrote(message, changes);
        let files = self.history.get(&commit)?.clone();
        self.history.insert(sha.to_owned(), files);
        self.landed.insert(sha.to_owned(), commit);
        Some(())
    }

    /// GitLab's answer to a commit of several actions: each
    /// `last_commit_id` compared first, and then the actions made on the
    /// branch's head, refusing a file made where one is and one changed or
    /// deleted where none is.
    pub(super) fn gitlab_commit(&mut self, body: &Value) -> Option<Response> {
        let refused = |message: &str| Some(answer(400, &json!({ "message": message })));
        if text(body, "branch")? != BRANCH || self.holds == Holds::Others {
            return refused("You can only create or edit files when you are on a branch");
        }
        let mut changes = Changes::new();
        for action in body.get("actions")?.as_array()? {
            let path = text(action, "file_path")?;
            let revision = text(action, "last_commit_id");
            let held = self.files.get(&path);
            let content = match text(action, "content") {
                Some(content) => Some(decode_base64(&content)?),
                None => None,
            };
            match (text(action, "action")?.as_str(), held) {
                ("create", None) => {}
                ("create", Some(_)) => return refused("A file with this name already exists"),
                ("update" | "delete", None) => {
                    return refused("A file with this name doesn't exist");
                }
                ("update" | "delete", Some(file)) => {
                    if revision? != file.commit {
                        return refused(
                            "You are attempting to update a file that has changed since you started editing it.",
                        );
                    }
                }
                _ => return None,
            }
            changes.push((path, content));
        }
        let commit = self.wrote(text(body, "commit_message")?, changes);
        Some(answer(201, &json!({ "id": commit })))
    }

    /// Forgejo's answer to a write of several files, each made only where
    /// none is and removed only at the blob it names.
    pub(super) fn forgejo_files(&mut self, body: &Value) -> Option<Response> {
        if text(body, "branch")? != BRANCH || self.holds == Holds::Others {
            return Some(answer(404, &json!({"message": "Branch not found"})));
        }
        let mut changes = Changes::new();
        for file in body.get("files")?.as_array()? {
            let path = text(file, "path")?;
            let held = self.files.get(&path).map(|file| blob(&file.content));
            if held != text(file, "sha") {
                let body = json!({"message": "the file is not what the write expects"});
                return Some(answer(422, &body));
            }
            let content = match text(file, "content") {
                Some(content) => Some(decode_base64(&content)?),
                None => None,
            };
            changes.push((path, content));
        }
        let commit = self.wrote(text(body, "message")?, changes);
        Some(answer(
            201,
            &json!({"files": [], "commit": {"sha": commit}}),
        ))
    }
}
