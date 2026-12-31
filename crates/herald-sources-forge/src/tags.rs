//! A repository's version tags on each forge, listed newest first and each
//! read in full where its listing leaves its time or message out
//! (ADR-0031).

use herald_ports::Answered as _;
use herald_wire::SourceError;
use jiff::Timestamp;
use lunarlight_forge::Tag;
use lunarlight_http::Response;
use serde::Deserialize;

use crate::Forge;
use crate::limited::answered;
use crate::wire::ForgeTag;

/// A tag as a forge's listing names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Listed {
    /// In full: the listing names all a tag's event takes.
    Read(ForgeTag),
    /// By its name alone, as GitHub's REST API lists one, to be read in
    /// full.
    Named(String),
}

impl Listed {
    /// `tag`, in full where its listing says when it was made, and else by
    /// its name, as one that points at a tag of a tag is.
    pub(crate) fn dated(tag: Tag) -> Self {
        let read = ForgeTag::from(tag);
        match read.date {
            Some(_) => Self::Read(read),
            None => Self::Named(read.name),
        }
    }

    /// The tag's name.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Read(tag) => &tag.name,
            Self::Named(name) => name,
        }
    }
}

impl From<Tag> for ForgeTag {
    fn from(tag: Tag) -> Self {
        Self {
            name: tag.name().to_owned(),
            message: tag.message().map(ToOwned::to_owned),
            date: tag.created().or_else(|| tag.committed()),
        }
    }
}

/// A tag, as GitHub lists it.
#[derive(Deserialize)]
struct GitHubTag {
    name: String,
}

/// A tag, as GitLab lists it.
#[derive(Deserialize)]
struct GitLabTag {
    name: String,
    message: Option<String>,
    created_at: Option<Timestamp>,
    commit: Option<GitLabCommit>,
}

#[derive(Deserialize)]
struct GitLabCommit {
    committed_date: Option<Timestamp>,
}

/// A tag, as Forgejo and Gitea list it: annotated where its id is not its
/// commit's.
#[derive(Deserialize)]
struct ForgejoTag {
    name: String,
    message: Option<String>,
    id: String,
    commit: ForgejoCommit,
}

#[derive(Deserialize)]
struct ForgejoCommit {
    sha: String,
    /// When a lightweight tag's commit was committed, or an annotated tag
    /// was tagged.
    created: Option<Timestamp>,
}

/// `message` where it holds more than white space.
fn worded(message: Option<String>) -> Option<String> {
    message.filter(|message| !message.trim().is_empty())
}

impl From<GitLabTag> for Listed {
    fn from(tag: GitLabTag) -> Self {
        Self::Read(ForgeTag {
            date: tag
                .created_at
                .or_else(|| tag.commit.and_then(|commit| commit.committed_date)),
            message: worded(tag.message),
            name: tag.name,
        })
    }
}

impl From<ForgejoTag> for Listed {
    fn from(tag: ForgejoTag) -> Self {
        let annotated = tag.id != tag.commit.sha;
        Self::Read(ForgeTag {
            name: tag.name,
            message: worded(tag.message).filter(|_| annotated),
            date: tag.commit.created,
        })
    }
}

impl Forge {
    /// The tags the forge's answer to [`crate::Origin::tags_request`] lists,
    /// newest first as the forge orders them, parsing no more than `limit`
    /// bytes.
    pub(crate) fn tags(
        self,
        response: &Response,
        limit: usize,
    ) -> Result<Vec<Listed>, SourceError> {
        let what = self.api().tags;
        answered(self, what, response)?;
        let body = response.whole();
        Ok(match self {
            Self::GitHub => herald_wire::read::<Vec<GitHubTag>>(what, limit, body)?
                .into_iter()
                .map(|tag| Listed::Named(tag.name))
                .collect(),
            Self::GitLab => herald_wire::read::<Vec<GitLabTag>>(what, limit, body)?
                .into_iter()
                .map(Listed::from)
                .collect(),
            Self::Forgejo => herald_wire::read::<Vec<ForgejoTag>>(what, limit, body)?
                .into_iter()
                .map(Listed::from)
                .collect(),
        })
    }

    /// The page of the tag `tag` of the repository whose page is `page`:
    /// on GitHub and Forgejo the page its Release has once there is one.
    pub(crate) fn tag_page(self, page: &str, tag: &str) -> String {
        let page = page.trim_end_matches('/');
        let tag = crate::forge::segments(tag);
        match self {
            Self::GitHub | Self::Forgejo => format!("{page}/releases/tag/{tag}"),
            Self::GitLab => format!("{page}/-/tags/{tag}"),
        }
    }
}

#[cfg(test)]
mod tests;
