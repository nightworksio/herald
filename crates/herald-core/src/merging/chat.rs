//! The chat gestures that queue a pull request or take it out of a queue
//! whose `enter` is `{ chat = true }`: no forge records them, so herald
//! keeps them, one record for each repository, each mark naming who made it
//! on the forge, where and when, and the head it vouches for (ADR-0098
//! decision 6).

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::MOST_ENTERED;

/// The most chat marks kept for one pull request: the oldest go first.
pub const MOST_CHAT_MARKS: usize = 20;

/// The most pull requests one repository's chat marks are kept for: the
/// one marked longest ago goes first.
pub const MOST_CHAT_PULLS: usize = 2 * MOST_ENTERED;

/// The repository a record of chat marks is of: its forge's API and its
/// full path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatKey {
    /// The base URL of the forge's API.
    pub api: String,
    /// The repository's full path.
    pub repository: String,
}

impl fmt::Display for ChatKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.api, self.repository)
    }
}

/// One chat gesture: a press that queued a pull request or took it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMark {
    /// herald's own id of it, drawn at random: no two marks share it.
    pub id: u64,
    /// Whether it queues the pull request; otherwise it takes it out.
    pub into: bool,
    /// The presser's login on the forge, signed in at the press.
    pub by: String,
    /// When herald recorded it.
    pub at: Timestamp,
    /// The head it vouches for: the head of the post it was made on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The destination it was made on, as the config names it.
    pub destination: String,
    /// The presser's id on that destination's platform.
    pub user: String,
}

/// Every chat mark herald keeps for one repository, by pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMarks {
    /// The repository.
    pub key: ChatKey,
    /// Each pull request's marks, by its number, oldest first.
    #[serde(default)]
    pub pulls: BTreeMap<u64, Vec<ChatMark>>,
}

impl ChatMarks {
    /// No marks yet for the repository `key`.
    #[must_use]
    pub const fn new(key: ChatKey) -> Self {
        Self {
            key,
            pulls: BTreeMap::new(),
        }
    }

    /// `mark` kept for the pull request `number`, after its others, the
    /// oldest of them dropped past [`MOST_CHAT_MARKS`], and the pull request
    /// marked longest ago dropped past [`MOST_CHAT_PULLS`].
    pub fn mark(&mut self, number: u64, mark: ChatMark) {
        let marks = self.pulls.entry(number).or_default();
        marks.push(mark);
        let over = marks.len().saturating_sub(MOST_CHAT_MARKS);
        marks.drain(..over);
        let mut others: Vec<(Option<Timestamp>, u64)> = self
            .pulls
            .iter()
            .filter(|(kept, _)| **kept != number)
            .map(|(kept, marks)| (marks.last().map(|mark| mark.at), *kept))
            .collect();
        others.sort_unstable();
        let over = self.pulls.len().saturating_sub(MOST_CHAT_PULLS);
        for (_, oldest) in others.into_iter().take(over) {
            self.pulls.remove(&oldest);
        }
    }

    /// Whether the newest mark on the pull request `number` queues it.
    #[must_use]
    pub fn queued(&self, number: u64) -> bool {
        self.pulls
            .get(&number)
            .and_then(|marks| marks.last())
            .is_some_and(|mark| mark.into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(id: u64, into: bool, at: i64) -> ChatMark {
        ChatMark {
            id,
            into,
            by: "ada".to_owned(),
            at: Timestamp::from_second(at).unwrap(),
            head: Some("h1".to_owned()),
            destination: "team".to_owned(),
            user: "U1".to_owned(),
        }
    }

    fn marks() -> ChatMarks {
        ChatMarks::new(ChatKey {
            api: "https://api.github.com".to_owned(),
            repository: "o/r".to_owned(),
        })
    }

    #[test]
    fn a_pull_request_is_queued_while_its_newest_mark_queues_it() {
        let mut kept = marks();
        assert!(!kept.queued(7));
        kept.mark(7, mark(1, true, 10));
        assert!(kept.queued(7));
        kept.mark(7, mark(2, false, 20));
        assert!(!kept.queued(7));
        assert_eq!(kept.key.to_string(), "https://api.github.com/o/r");
    }

    #[test]
    fn the_oldest_marks_and_the_pull_request_marked_longest_ago_go_first() {
        let mut kept = marks();
        let most = u64::try_from(MOST_CHAT_MARKS).unwrap();
        for id in 0..=most {
            kept.mark(7, mark(id, id % 2 == 0, i64::try_from(id).unwrap()));
        }
        let ids: Vec<u64> = kept.pulls[&7].iter().map(|mark| mark.id).collect();
        assert_eq!(ids, (1..=most).collect::<Vec<_>>());
        let pulls = u64::try_from(MOST_CHAT_PULLS).unwrap();
        for number in 100..100 + pulls {
            kept.mark(
                number,
                mark(number, true, 1000 + i64::try_from(number).unwrap()),
            );
        }
        assert_eq!(kept.pulls.len(), MOST_CHAT_PULLS);
        assert!(!kept.pulls.contains_key(&7));
        kept.mark(1, mark(1, true, 0));
        assert_eq!(kept.pulls.len(), 2 * MOST_ENTERED);
        assert!(kept.pulls.contains_key(&1));
        assert!(!kept.pulls.contains_key(&100));
        kept.mark(1, mark(2, false, 5000));
        kept.mark(50, mark(3, true, 6000));
        assert_eq!(kept.pulls.len(), 2 * MOST_ENTERED);
        assert!(kept.pulls.contains_key(&1));
        assert!(kept.pulls.contains_key(&50));
        assert!(!kept.pulls.contains_key(&101));
    }
}
