//! The facts a rule that queues a pull request is judged by, read on the
//! forge: its listing, the bump its title or Dependabot's commit metadata
//! names, its changed paths, approvals, pushes and checks (ADR-0124).

use std::collections::BTreeMap;

use herald_core::merging::{Facts, MOST_ENTERED, Needs};
use herald_core::{Bumped, dependabot, read_moved};
use herald_kinds::{Branched, Candidate, Holds, Proved, RuleAsked, Unpolled};
use herald_ports::{DynHttp, Erased};
use serde::Deserialize;

use super::{ForgeMergeReader, Opened, arrived, forgejo, github, gitlab};
use crate::Forge;

/// A commit's message, as GitHub and GitLab give it.
#[derive(Deserialize)]
struct Message {
    message: String,
}

/// A commit, as Forgejo gives it.
#[derive(Deserialize)]
struct Committed {
    commit: Message,
}

/// What a commit is called in an error.
const COMMIT: &str = "the head commit";

/// The packages `title` names a bump of by herald's shipped bump patterns,
/// each with its size where the title gives where it goes from.
fn titled(title: &str) -> Option<Vec<Bumped>> {
    read_moved(&[], title).map(|moved| vec![Bumped::from(&moved)])
}

/// Whether `bumps` were read, each with its size.
fn sized(bumps: Option<&[Bumped]>) -> bool {
    bumps.is_some_and(|bumps| bumps.iter().all(|bumped| bumped.size.is_some()))
}

impl ForgeMergeReader {
    /// What proves the pull request `pull`, by its number and head, green
    /// on `branched`.
    pub(super) async fn proving(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: (u64, &str),
        branched: &Branched,
    ) -> Result<Proved, Unpolled> {
        match self.forge() {
            Forge::GitHub => github::proved(self, http, pull, branched).await,
            Forge::GitLab => gitlab::proved(self, http, pull, branched).await,
            Forge::Forgejo => forgejo::proved(self, http, pull, branched).await,
        }
    }

    /// The message of the commit `head`.
    async fn message(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        head: &str,
    ) -> Result<String, Unpolled> {
        Ok(match self.forge() {
            Forge::GitHub => {
                let path = format!("/git/commits/{head}");
                self.needed::<Message>(http, self.get(&path)?, COMMIT)
                    .await?
                    .message
            }
            Forge::GitLab => {
                let path = format!("/repository/commits/{head}");
                self.needed::<Message>(http, self.get(&path)?, COMMIT)
                    .await?
                    .message
            }
            Forge::Forgejo => {
                let path = format!("/git/commits/{head}");
                self.needed::<Committed>(http, self.get(&path)?, COMMIT)
                    .await?
                    .commit
                    .message
            }
        })
    }

    /// Every path `pull` changes, where the forge listed them whole.
    async fn changed(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: &Opened,
    ) -> Result<Option<Vec<String>>, Unpolled> {
        let path = crate::queue::files_path(self.forge(), pull.number);
        let listed: Vec<crate::queue::File> = self
            .needed(http, self.get(&path)?, crate::queue::FILES)
            .await?;
        let changed = crate::queue::changed(listed);
        Ok(changed.whole.then(|| changed.paths.into_iter().collect()))
    }

    /// Whether `pull`'s head is on a fork: on a repository other than the
    /// queue's, by the forge's word or its head's repository, a fork since
    /// deleted counted as one.
    fn fork(&self, pull: &Opened) -> Option<bool> {
        pull.forked.or_else(|| {
            let repository = pull.head_repository.as_deref();
            Some(repository.is_none_or(|held| !held.eq_ignore_ascii_case(self.origin.path())))
        })
    }

    /// `pull` with the facts a rule is judged by, the costly ones read
    /// where `asked` needs them, its checks proved on `branched` where one
    /// is given.
    async fn candidate(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        pull: Opened,
        (asked, branched): (RuleAsked, Option<&Branched>),
        roles: &mut BTreeMap<String, Holds>,
    ) -> Result<Candidate, Unpolled> {
        let Needs {
            paths,
            bumps,
            approved,
            arrived: pushed,
            ..
        } = asked.needs;
        let mut bumped = titled(&pull.title);
        if bumps && !sized(bumped.as_deref()) {
            bumped = dependabot(&self.message(http, &pull.head).await?).or(bumped);
        }
        let changed = if paths {
            self.changed(http, &pull).await?
        } else {
            None
        };
        let approval = if approved {
            let (approves, whole) = self
                .approved(http, &pull, (asked.least, asked.skew), roles)
                .await?;
            whole.then_some(approves)
        } else {
            None
        };
        let arrival = if pushed {
            arrived(&self.pushes(http, &pull).await?.0)
        } else {
            None
        };
        let proved = match branched {
            Some(branched) => Some(
                self.proving(http, (pull.number, &pull.head), branched)
                    .await?,
            ),
            None => None,
        };
        Ok(Candidate {
            facts: Facts {
                fork: self.fork(&pull),
                author: pull.author,
                bot: pull.bot,
                labels: pull.labels,
                bumps: bumped,
                paths: changed,
                green: None,
                approved: approval,
                arrived: arrival,
            },
            number: pull.number,
            head: pull.head,
            draft: pull.draft,
            proved,
        })
    }

    /// The open pull requests into `branch`, or the one `asked` names, as
    /// candidates a rule is judged by.
    pub(super) async fn candidates_of(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        branch: &str,
        asked: RuleAsked,
    ) -> Result<Vec<Candidate>, Unpolled> {
        let opened = match asked.number {
            Some(number) => self
                .opened_one(http, (branch, number))
                .await?
                .into_iter()
                .collect(),
            None => match self.forge() {
                Forge::GitHub => github::opened(self, http, branch).await?,
                Forge::GitLab => gitlab::opened(self, http, branch).await?,
                Forge::Forgejo => forgejo::opened(self, http, branch).await?,
            },
        };
        let costly = asked.needs != Needs::default();
        if costly && opened.len() > MOST_ENTERED {
            return Err(Unpolled::Unreadable(format!(
                "more than {MOST_ENTERED} open pull requests into the branch would each be read for a rule, and herald reads no more"
            )));
        }
        let branched = if asked.needs.checks {
            Some(self.branched(http, branch).await?)
        } else {
            None
        };
        let mut roles = BTreeMap::new();
        let mut candidates = Vec::with_capacity(opened.len());
        for pull in opened {
            let asking = (asked, branched.as_ref());
            candidates.push(self.candidate(http, pull, asking, &mut roles).await?);
        }
        Ok(candidates)
    }
}

#[cfg(test)]
mod tests;
