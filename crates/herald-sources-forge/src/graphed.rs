//! A repository's tags listed through GitHub's GraphQL API, the newest
//! tagged commit first, as its REST API lists them by name alone
//! (ADR-0128).

use herald_kinds::Unpolled;
use herald_ports::{Answered as _, Answering as _};
use lunarlight_http::DynHttp;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::forge::authorized;
use crate::graphql::{graphql_of, queried};
use crate::{Forge, SourceOptions, Token};

/// What GitHub's GraphQL answer to a listing of tags is called.
const WHAT: &str = "GitHub's GraphQL listing of tags";

/// The most nodes GitHub's GraphQL API lists of one connection at once.
const MOST_FIRST: usize = 100;

/// The query listing a repository's tags, the newest tagged commit first.
const QUERY: &str = "query($owner: String!, $name: String!, $page: Int!, $after: String) { repository(owner: $owner, name: $name) { refs(refPrefix: \"refs/tags/\", first: $page, after: $after, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) { pageInfo { hasNextPage endCursor } nodes { name } } } }";

/// The GraphQL endpoint a source on `forge` with `options` lists its tags
/// through, where it reads with `token`: GitHub's, which answers no
/// request without one.
pub(crate) fn tags_graph(
    forge: Forge,
    options: &SourceOptions,
    token: Option<&Token>,
) -> Option<String> {
    (forge == Forge::GitHub && token.is_some()).then(|| graphql_of(forge, options))
}

/// How a listing of tags through GraphQL is asked.
pub(crate) struct Graphed<'a> {
    /// The endpoint.
    pub(crate) endpoint: &'a str,
    /// The token it is asked with.
    pub(crate) token: Option<&'a Token>,
    /// The repository's full path, `owner/name`.
    pub(crate) path: &'a str,
    /// How many tags a page lists.
    pub(crate) page: usize,
    /// The most pages one poll reads.
    pub(crate) pages: usize,
    /// The most bytes of an answer read.
    pub(crate) parse: usize,
}

/// GitHub's answer.
#[derive(Deserialize)]
struct Envelope {
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<Value>,
}

#[derive(Deserialize)]
struct Data {
    repository: Option<Repository>,
}

#[derive(Deserialize)]
struct Repository {
    refs: Option<Refs>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Refs {
    page_info: PageInfo,
    nodes: Vec<Named>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

impl Graphed<'_> {
    /// The names of the tags it lists through `http`, newest first: the
    /// first page, and where the listing was `read` before, each next one
    /// while the last holds none `seen`, up to its most pages; and whether
    /// it stopped there before a page held one seen.
    ///
    /// # Errors
    ///
    /// Where GitHub cannot be reached, refuses the request, or answers
    /// with no listing.
    pub(crate) async fn names(
        &self,
        http: &(dyn DynHttp + '_),
        (read, seen): (bool, &(dyn Fn(&str) -> bool + Sync)),
    ) -> Result<(Vec<String>, bool), Unpolled> {
        let (owner, name) = self.path.split_once('/').unwrap_or((self.path, ""));
        let mut names: Vec<String> = Vec::new();
        let mut after: Option<String> = None;
        let last = self.pages.max(1);
        let mut page = 1;
        loop {
            let body = json!({
                "query": QUERY,
                "variables": {
                    "owner": owner,
                    "name": name,
                    "page": self.page.clamp(1, MOST_FIRST),
                    "after": after,
                },
            });
            let request = authorized(
                Forge::GitHub,
                queried(self.endpoint, &body, self.parse),
                self.token,
            );
            let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
            crate::limited::checked(Forge::GitHub, WHAT, &answer)?;
            let refs = match herald_wire::read::<Envelope>(WHAT, self.parse, answer.whole())
                .map_err(Unpolled::unreadable)?
            {
                Envelope {
                    data:
                        Some(Data {
                            repository: Some(Repository { refs: Some(refs) }),
                        }),
                    ..
                } => refs,
                Envelope { errors, .. } => {
                    return Err(Unpolled::Unreadable(format!(
                        "{WHAT} holds no tags: {}",
                        Value::from(errors)
                    )));
                }
            };
            let reached = refs.nodes.iter().any(|node| seen(&node.name));
            for node in refs.nodes {
                if !names.contains(&node.name) {
                    names.push(node.name);
                }
            }
            let next = refs
                .page_info
                .end_cursor
                .filter(|_| refs.page_info.has_next_page);
            match next {
                Some(_) if read && !reached && page == last => return Ok((names, true)),
                Some(next) if read && !reached => {
                    after = Some(next);
                    page += 1;
                }
                _ => return Ok((names, false)),
            }
        }
    }
}

#[cfg(test)]
mod tests;
