//! A repository's tags listed through GitHub's GraphQL API, the newest
//! tagged commit first, as its REST API lists them by name alone
//! (ADR-0128).

use herald_kinds::Unpolled;
use jiff::Timestamp;
use lunarlight_forge::{Cursor, Every, Judged, Limits, Tag, Validators};
use lunarlight_http::DynHttp;

use crate::asked::{at, found};
use crate::graphql::graphql_of;
use crate::tags::Listed;
use crate::{Forge, SourceOptions, Token};

/// What GitHub's GraphQL answer to a listing of tags is called.
const WHAT: &str = "GitHub's GraphQL listing of tags";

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
    /// The REST API the endpoint is beside.
    pub(crate) api: &'a str,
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

impl Graphed<'_> {
    /// The tags it lists through `http`, newest first: the first page, and
    /// where the listing was read before, as `seen` holds the names it saw,
    /// each next one while the last holds none of them, up to its most
    /// pages; and whether it stopped there before a page held one.
    ///
    /// # Errors
    ///
    /// Where GitHub cannot be reached, refuses the request, or answers
    /// with no listing.
    pub(crate) async fn tags(
        &self,
        http: &(dyn DynHttp + '_),
        seen: Option<Vec<String>>,
    ) -> Result<(Vec<Listed>, bool), Unpolled> {
        let polled = found(http, WHAT, self.reading(seen)).await?;
        let cut = polled.cut();
        let mut listed: Vec<Listed> = Vec::new();
        for tag in polled.into_items().into_iter().map(Judged::into_item) {
            if !listed.iter().any(|kept| kept.name() == tag.name()) {
                listed.push(Listed::dated(tag));
            }
        }
        Ok((listed, cut))
    }

    /// The poll that reads the listing back to a name of `seen`. A listing
    /// read before that held no tag is read back too, as its cursor's mark
    /// says.
    fn reading(&self, seen: Option<Vec<String>>) -> Result<Every<Tag>, lunarlight_forge::Error> {
        let mark = seen.as_ref().map(|_| Timestamp::UNIX_EPOCH);
        let cursor = Cursor::new(Validators::default(), mark, seen.unwrap_or_default());
        let limits = Limits::new().answer(self.parse).page(self.page);
        Ok(at(Forge::GitHub, self.api, self.token, limits)?
            .graphql_at(self.endpoint)?
            .repository(self.path)?
            .tags_newest_first()
            .read_back(cursor, self.pages.max(1))
            .every())
    }
}

#[cfg(test)]
mod tests;
