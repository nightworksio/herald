//! The facts a rule that queues a pull request is judged by, read on the
//! forge: its listing, the bump its title or Dependabot's commit metadata
//! names, its changed paths, approvals, pushes and checks (ADR-0124).

use std::collections::{BTreeMap, BTreeSet};

use herald_core::merging::{Facts, MOST_ENTERED, Needs};
use herald_core::{Bumped, proposed, read_moved};
use herald_kinds::{Branched, Candidate, Holds, Proved, RuleAsked, Unpolled};
use lunarlight_forge::Account;
use lunarlight_http::DynHttp;

use super::{ForgeMergeReader, Opened, arrived, forgejo, github, gitlab};
use crate::Forge;
use crate::queue::FILES;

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
        http: &(dyn DynHttp + '_),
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
    async fn message(&self, http: &(dyn DynHttp + '_), head: &str) -> Result<String, Unpolled> {
        let asked = self.repository()?.commit(head);
        let commit = self.needed(http, COMMIT, asked).await?;
        Ok(commit.message().to_owned())
    }

    /// Every path the pull request `number` changes, or changes from, where
    /// the forge listed them whole.
    async fn changed(
        &self,
        http: &(dyn DynHttp + '_),
        number: u64,
    ) -> Result<Option<Vec<String>>, Unpolled> {
        let asked = self.repository()?.changed_files(number);
        let listed = self.needed(http, FILES, asked).await?;
        let counted = (number, listed.items().len());
        if !listed.whole()
            || (self.forge() == Forge::GitLab && !gitlab::listed_all(self, http, counted).await?)
        {
            return Ok(None);
        }
        let paths: BTreeSet<&str> = listed
            .items()
            .iter()
            .flat_map(|file| [Some(file.path()), file.previous()])
            .flatten()
            .collect();
        Ok(Some(paths.into_iter().map(ToOwned::to_owned).collect()))
    }

    /// Whether `opened`'s head is on a fork: on a repository other than the
    /// queue's, by the forge's word or its head's repository, a fork since
    /// deleted counted as one.
    fn fork(&self, Opened { pull, .. }: &Opened) -> bool {
        match self.forge() {
            Forge::GitLab => pull.fork().unwrap_or(true),
            Forge::GitHub | Forge::Forgejo => pull
                .head_repository()
                .is_none_or(|held| !held.eq_ignore_ascii_case(self.origin.path())),
        }
    }

    /// Whether the account of `opened`'s author is a bot's, where the forge
    /// marks one, as GitHub alone does.
    fn bot(&self, Opened { pull, .. }: &Opened) -> Option<bool> {
        pull.author()
            .filter(|_| self.forge() == Forge::GitHub)
            .map(Account::bot)
    }

    /// `pull` with the facts a rule is judged by, the costly ones read
    /// where `asked` needs them, its checks proved on `branched` where one
    /// is given.
    async fn candidate(
        &self,
        http: &(dyn DynHttp + '_),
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
        let mut bumped = titled(pull.pull.title());
        if bumps && !sized(bumped.as_deref()) {
            bumped = proposed(&self.message(http, &pull.head).await?, bumped);
        }
        let changed = if paths {
            self.changed(http, pull.pull.number()).await?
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
                self.proving(http, (pull.pull.number(), &pull.head), branched)
                    .await?,
            ),
            None => None,
        };
        Ok(Candidate {
            facts: Facts {
                fork: Some(self.fork(&pull)),
                author: pull.pull.author().map(|author| author.login().to_owned()),
                bot: self.bot(&pull),
                labels: pull.pull.labels().to_vec(),
                bumps: bumped,
                paths: changed,
                green: None,
                approved: approval,
                arrived: arrival,
            },
            number: pull.pull.number(),
            draft: pull.pull.draft(),
            head: pull.head,
            proved,
        })
    }

    /// The open pull requests into `branch`, or the one `asked` names, as
    /// candidates a rule is judged by.
    pub(super) async fn candidates_of(
        &self,
        http: &(dyn DynHttp + '_),
        branch: &str,
        asked: RuleAsked,
    ) -> Result<Vec<Candidate>, Unpolled> {
        let opened = match asked.number {
            Some(number) => self
                .opened_one(http, (branch, number))
                .await?
                .into_iter()
                .collect(),
            None => self.opened(http, branch).await?,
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
