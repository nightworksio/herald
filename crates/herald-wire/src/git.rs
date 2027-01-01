//! The branch the static signed log is committed to: its head read, and
//! files written to it in one commit, which the branch moves to only where
//! its head is still the commit's parent (ADR-0060), through Lunarlight's
//! forge client (ADR-0149).

use lunarlight_forge::{Error, Files, Flow, Forge, Kind, Repository, run};
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;

use crate::{SourceError, api};

/// What GitHub's answers are read as.
const BRANCH: &str = "the static log's branch";

/// A branch of a repository, reached at a GitHub API with a token that
/// may push to it.
#[derive(Debug, Clone, Copy)]
pub struct Branch<'a> {
    /// The API's base URL.
    pub api: &'a str,
    /// The repository, as `owner/name`.
    pub repository: &'a str,
    /// The branch's name.
    pub branch: &'a str,
    /// The token.
    pub token: &'a Secret<String>,
}

/// One file of a commit: written with its text, or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    /// Its path.
    pub path: &'a str,
    /// Its text; `None` where it is removed.
    pub text: Option<&'a str>,
}

/// What a commit is made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Onto<'a> {
    /// Nothing: the branch is not there, and is made with the commit's files
    /// alone.
    Nothing,
    /// The branch's head, whose other files stay.
    Head(&'a str),
    /// The branch's head, none of whose files stay.
    Replaced(&'a str),
}

/// Why the branch was not read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwritten {
    /// Another wrote the branch first.
    Moved,
    /// GitHub did not answer, for this reason.
    Unreachable(String),
    /// GitHub refused it, or its answer was not read, for this reason.
    Refused(String),
}

impl From<Error> for Unwritten {
    fn from(error: Error) -> Self {
        if let Some(unanswered) = error.unanswered_by() {
            return Self::Unreachable(unanswered.to_string());
        }
        match error.reason() {
            Kind::Conflict => Self::Moved,
            _ => Self::Refused(SourceError::of_forge(BRANCH, &error).to_string()),
        }
    }
}

/// What the flow `asked` finds through `http`.
async fn found<F: Flow<Error = Error>>(
    http: &(dyn DynHttp + '_),
    asked: Result<F, Error>,
) -> Result<F::Output, Unwritten> {
    Ok(run(asked?, http).await?)
}

impl Branch<'_> {
    fn repository(&self) -> Result<Repository, Error> {
        api::reached(Forge::GitHub, self.api, self.token)?.repository(self.repository)
    }

    /// The commit the branch's head is at, asked through `http`; none where
    /// there is no such branch.
    ///
    /// # Errors
    ///
    /// Where GitHub could not be reached, refused it or answered no branch.
    pub async fn head(&self, http: &(dyn DynHttp + '_)) -> Result<Option<String>, Unwritten> {
        let asked = self
            .repository()
            .and_then(|repository| repository.branch(self.branch));
        let branch = found(http, asked).await?;
        Ok(branch.map(|branch| branch.sha().to_owned()))
    }

    /// The commit writing `entries`, saying `message`, on what `onto` names,
    /// the branch at it, made through `http`.
    ///
    /// # Errors
    ///
    /// Where GitHub could not be reached or refused a step, or the branch's
    /// head is not the one `onto` names.
    pub async fn commit(
        &self,
        http: &(dyn DynHttp + '_),
        (message, entries): (&str, &[Entry<'_>]),
        onto: Onto<'_>,
    ) -> Result<String, Unwritten> {
        let files = entries
            .iter()
            .fold(Files::new(message), |files, entry| match entry.text {
                Some(text) => files.hold(entry.path, text),
                None => files.remove(entry.path),
            });
        let repository = self.repository()?;
        let committed = match onto {
            Onto::Nothing => found(http, repository.found_branch(self.branch, &files)).await,
            Onto::Head(head) => found(http, repository.commit_at(self.branch, &files, head)).await,
            Onto::Replaced(head) => {
                found(http, repository.replace_tree(self.branch, &files, head)).await
            }
        };
        committed.map(|committed| committed.commit().to_owned())
    }
}

#[cfg(test)]
mod tests;
