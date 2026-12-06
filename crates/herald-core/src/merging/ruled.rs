//! The entries a rule made: no forge records them, so herald keeps them,
//! one record for each repository, each naming the rule, the head it
//! vouches for and when it entered or left, so the same head never enters
//! by the same rule twice (ADR-0124).

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::{ChatKey, MOST_CHAT_MARKS, MOST_CHAT_PULLS};

/// One rule's mark on a pull request: the head it entered, or herald's
/// taking it out once the rule stopped holding for that head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleMark {
    /// herald's own id of it, drawn at random: no two marks share it.
    pub id: u64,
    /// The rule's name.
    pub rule: String,
    /// The head it vouches for.
    pub head: String,
    /// When herald recorded it.
    pub at: Timestamp,
    /// Whether it enters the pull request; otherwise it takes it out.
    pub into: bool,
}

/// Every rule mark herald keeps for one repository, by pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleMarks {
    /// The repository.
    pub key: ChatKey,
    /// Each pull request's marks, by its number, oldest first.
    #[serde(default)]
    pub pulls: BTreeMap<u64, Vec<RuleMark>>,
}

impl RuleMarks {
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
    pub fn mark(&mut self, number: u64, mark: RuleMark) {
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

    /// Whether the rule `rule` ever marked the head `head` of the pull
    /// request `number`: such a head never enters by it again.
    #[must_use]
    pub fn marked(&self, number: u64, (rule, head): (&str, &str)) -> bool {
        self.pulls.get(&number).is_some_and(|marks| {
            marks
                .iter()
                .any(|mark| mark.rule == rule && mark.head == head)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(id: u64, rule: &str, head: &str, at: i64) -> RuleMark {
        RuleMark {
            id,
            rule: rule.to_owned(),
            head: head.to_owned(),
            at: Timestamp::from_second(at).unwrap(),
            into: true,
        }
    }

    fn marks() -> RuleMarks {
        RuleMarks::new(ChatKey {
            api: "https://api.github.com".to_owned(),
            repository: "o/r".to_owned(),
        })
    }

    #[test]
    fn a_head_a_rule_marked_is_marked_for_that_rule_alone() {
        let mut kept = marks();
        kept.mark(7, mark(1, "upgrades", "h1", 10));
        assert!(kept.marked(7, ("upgrades", "h1")));
        assert!(!kept.marked(7, ("upgrades", "h2")));
        assert!(!kept.marked(7, ("docs", "h1")));
        assert!(!kept.marked(8, ("upgrades", "h1")));
    }

    #[test]
    fn the_oldest_marks_and_the_pull_request_marked_longest_ago_go_first() {
        let mut kept = marks();
        let most = u64::try_from(MOST_CHAT_MARKS).unwrap();
        for id in 0..=most {
            kept.mark(
                7,
                mark(id, "r", &format!("h{id}"), i64::try_from(id).unwrap()),
            );
        }
        assert!(!kept.marked(7, ("r", "h0")));
        assert!(kept.marked(7, ("r", "h1")));
        let pulls = u64::try_from(MOST_CHAT_PULLS).unwrap();
        for number in 100..100 + pulls {
            kept.mark(
                number,
                mark(number, "r", "h", 1000 + i64::try_from(number).unwrap()),
            );
        }
        assert_eq!(kept.pulls.len(), MOST_CHAT_PULLS);
        assert!(!kept.pulls.contains_key(&7));
    }
}
