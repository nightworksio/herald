use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::profile::{Features, Pins, Threads};
use crate::revision::Revision;
use crate::route::{Delivery, SourceName};

/// One step of an announcement, in the order a destination takes them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Post the announcement.
    Post,
    /// Crosspost it.
    Crosspost,
    /// Open its thread.
    OpenThread,
    /// Post an overflow chunk, counted from one after the announcement.
    Chunk(u32),
    /// Pin it.
    Pin,
    /// Unpin the route's earlier pin.
    Unpin,
    /// Deliver it to every follower's inbox. Each delivery is kept as its
    /// own record, so an entry does not grow with its followers.
    Deliveries,
    /// Deliver it to one follower's inbox: what a destination is asked to
    /// send, never kept in the ledger.
    Deliver(String),
    /// Edit the post, part 0, or the overflow chunk `part` to the revision
    /// whose digest is `revision`.
    Edit {
        /// The digest of the revision.
        revision: String,
        /// The part edited.
        part: u32,
    },
    /// Delete the overflow chunk a revision no longer needs.
    Delete(u32),
    /// Rename the thread opened from the post to the name of the revision
    /// whose digest it holds.
    Rename(String),
    /// Deliver the revision whose digest it holds to every follower's inbox
    /// the deliveries reached. Each delivery is kept as its own record.
    Updates(String),
    /// Deliver the Note's deletion to every follower's inbox the deliveries
    /// reached (ADR-0048). Each delivery is kept as its own record.
    Deletes,
}

impl Step {
    /// Whether sending it again, where an earlier attempt may have landed,
    /// leaves what one send would: an edit, a deletion or a rename, which
    /// need not be read back first.
    #[must_use]
    pub const fn resendable(&self) -> bool {
        matches!(self, Self::Edit { .. } | Self::Delete(_) | Self::Rename(_))
    }

    /// Whether this step, once landed, leaves `earlier` nothing to stand
    /// for: an edit of a part supersedes an earlier revision's edit of it,
    /// and a part's deletion its post and every edit of it.
    fn supersedes(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (Self::Edit { part, .. }, Self::Edit { part: other, .. }) => part == other,
            (Self::Rename(_), Self::Rename(_))
            | (Self::Updates(_), Self::Updates(_))
            | (Self::Delete(0), Self::Post) => true,
            (Self::Delete(part), Self::Chunk(other) | Self::Edit { part: other, .. }) => {
                part == other
            }
            _ => false,
        }
    }
}

/// What a destination answered when a step landed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Facts {
    /// The id of the message the step made or acted on.
    pub message: Option<String>,
    /// The id of the thread it made or posted into.
    pub thread: Option<String>,
    /// The message's permalink.
    pub permalink: Option<String>,
}

/// Where a step stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// A run sent it and recorded no answer, so it may or may not have landed.
    Attempted {
        /// When it was sent.
        at: Timestamp,
    },
    /// It landed.
    Landed {
        /// What the destination answered.
        facts: Facts,
    },
}

/// One step and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The step.
    pub step: Step,
    /// Where it stands.
    pub state: State,
}

/// The run holding an announcement, and until when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    /// The run holding it.
    pub holder: String,
    /// When the hold lapses.
    pub until: Timestamp,
}

/// Where one announcement stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "standing", rename_all = "kebab-case")]
pub enum Standing {
    /// No run has claimed it: herald has not begun it, or never had it.
    Pending,
    /// A run holds it.
    Announcing,
    /// Every step it wants landed.
    Announced,
    /// The last run stopped with steps it wants still to land.
    Stopped {
        /// The steps still to land.
        remaining: Vec<Step>,
    },
    /// The route passes over the event, so nothing of it is announced
    /// there; no ledger entry stands so, as herald keeps none for it.
    Passed,
}

/// The ledger's entry for one announcement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The announcement's key.
    pub key: Key,
    /// Each step a run has sent, and where it stands.
    pub records: Vec<Record>,
    /// The run holding the announcement, if one is.
    pub lease: Option<Lease>,
    /// The steps the run that last claimed it planned to have landed, where
    /// that run said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted: Option<Vec<Step>>,
    /// When a run last claimed it, which housekeeping expires it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed: Option<Timestamp>,
    /// When a poll last found its event again, already announced, where
    /// its time is not fixed: housekeeping expires it by the later of this
    /// and `claimed` (ADR-0128).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Timestamp>,
    /// What the steps it wants bring the post to show, where the run that
    /// last claimed it said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<Revision>,
    /// The key of the group whose announcement it was announced in, where
    /// it was one's member; it is then never announced alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// When its post was withdrawn, where it was (ADR-0048); the entry is
    /// kept, so what it announced stays on record, and a re-created release
    /// is announced under an identity of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<Timestamp>,
    /// The source whose event it announced, where the run that first
    /// claimed it knew; only that source's tombstone withdraws its post
    /// (ADR-0049).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceName>,
    /// The replacement of its post under way, where one is (ADR-0067).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacing: Option<crate::Replacing>,
    /// Each part of its post a run sent and never found again, which may
    /// still show what it showed (ADR-0067).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strays: Vec<crate::Stray>,
}

impl Entry {
    /// An entry for `key` with nothing sent.
    #[must_use]
    pub fn new(key: Key) -> Self {
        Self {
            key,
            records: Vec::new(),
            lease: None,
            wanted: None,
            claimed: None,
            found: None,
            revision: None,
            group: None,
            withdrawn: None,
            source: None,
            replacing: None,
            strays: Vec::new(),
        }
    }

    /// The entry, of an event that reached herald through `source`, where
    /// it names no source yet.
    #[must_use]
    pub fn through(mut self, source: Option<&SourceName>) -> Self {
        if self.source.is_none() {
            self.source = source.cloned();
        }
        self
    }

    /// The entry of a member announced in the group `key` at `at`, showing
    /// `revision`.
    #[must_use]
    pub fn grouped(key: Key, group: &str, revision: Revision, at: Timestamp) -> Self {
        Self {
            claimed: Some(at),
            revision: Some(revision),
            group: Some(group.to_owned()),
            ..Self::new(key)
        }
    }

    /// The entry bringing its post to show `revision`.
    #[must_use]
    pub fn revising(mut self, revision: Revision) -> Self {
        self.revision = Some(revision);
        self
    }

    /// The overflow chunks that landed and were not deleted since.
    #[must_use]
    pub fn chunks(&self) -> Vec<u32> {
        let mut chunks: Vec<u32> = self
            .records
            .iter()
            .filter_map(|record| match (&record.step, &record.state) {
                (Step::Chunk(part), State::Landed { .. }) => Some(*part),
                _ => None,
            })
            .collect();
        chunks.sort_unstable();
        chunks
    }

    /// The entry wanting every step of `wanted` landed.
    #[must_use]
    pub fn wanting(mut self, wanted: &[Step]) -> Self {
        self.wanted = Some(wanted.to_vec());
        self
    }

    /// Where the announcement stands at `now`.
    #[must_use]
    pub fn standing(&self, now: Timestamp) -> Standing {
        if self.lease.as_ref().is_some_and(|lease| lease.until > now) {
            return Standing::Announcing;
        }
        let remaining: Vec<Step> = match &self.wanted {
            Some(wanted) => self.pending(wanted).map(|planned| planned.step).collect(),
            None => self
                .records
                .iter()
                .filter(|record| matches!(record.state, State::Attempted { .. }))
                .map(|record| record.step.clone())
                .collect(),
        };
        if remaining.is_empty() {
            Standing::Announced
        } else {
            Standing::Stopped { remaining }
        }
    }

    /// Each step of `wanted` not yet landed, in order, to be verified first
    /// where it was attempted.
    pub(crate) fn pending<'a>(&'a self, wanted: &'a [Step]) -> impl Iterator<Item = Planned> + 'a {
        let chunks = self.chunks();
        wanted
            .iter()
            .filter_map(move |step| match self.state(step) {
                Some(State::Landed { .. }) => None,
                None if matches!(step, Step::Delete(part) if !self.holds(*part, &chunks)) => None,
                state => Some(Planned {
                    step: step.clone(),
                    verify_first: matches!(state, Some(State::Attempted { .. }))
                        && !step.resendable(),
                }),
            })
    }

    /// Whether the part `part` of its post landed, of the chunks `chunks`
    /// that did: the post for part 0, else the chunk.
    fn holds(&self, part: u32, chunks: &[u32]) -> bool {
        match part {
            0 => self.message(&Step::Post).is_some(),
            chunk => chunks.contains(&chunk),
        }
    }

    /// The entry claimed by `run` at `at`, and held by it until `until`.
    #[must_use]
    pub fn claimed_by(mut self, run: &str, at: Timestamp, until: Timestamp) -> Self {
        self.claimed = Some(at);
        self.held(run, until)
    }

    /// The entry with its lease held on until `until`, where `run` holds it;
    /// as it was where another run, or none, holds it.
    #[must_use]
    pub fn renewed(self, run: &str, until: Timestamp) -> Self {
        if self.lease.as_ref().is_some_and(|lease| lease.holder == run) {
            self.held(run, until)
        } else {
            self
        }
    }

    /// Whether housekeeping forgets it when it keeps entries no run claimed,
    /// and no poll found again, since `before`: one no run ever claimed is
    /// kept.
    #[must_use]
    pub fn expired(&self, before: Timestamp) -> bool {
        self.claimed
            .is_some_and(|claimed| claimed.max(self.found.unwrap_or(claimed)) < before)
    }

    /// The entry, its event found again by a poll at `at`.
    #[must_use]
    pub fn found_at(mut self, at: Timestamp) -> Self {
        self.found = Some(at);
        self
    }

    fn held(mut self, run: &str, until: Timestamp) -> Self {
        self.lease = Some(Lease {
            holder: run.to_owned(),
            until,
        });
        self
    }

    /// The entry with no run holding it.
    #[must_use]
    pub fn released(mut self) -> Self {
        self.lease = None;
        self
    }

    /// The entry with `step` sent, its answer not yet recorded: sent first
    /// at `at`, or when an earlier send of it went unanswered, so a send
    /// again goes under the key of the first.
    #[must_use]
    pub fn attempted(self, step: Step, at: Timestamp) -> Self {
        let at = match self.state(&step) {
            Some(State::Attempted { at: first }) => *first,
            _ => at,
        };
        self.with(step, State::Attempted { at })
    }

    /// The entry with `step` landed, as `facts` say, and no longer holding
    /// as a stray a part sent under the key it landed under.
    #[must_use]
    pub fn landed(self, step: Step, facts: Facts) -> Self {
        self.unstrayed(&step).with(step, State::Landed { facts })
    }

    /// What `step` answered, if it landed.
    #[must_use]
    pub fn facts(&self, step: &Step) -> Option<&Facts> {
        self.records
            .iter()
            .find(|record| &record.step == step)
            .and_then(|record| match &record.state {
                State::Landed { facts } => Some(facts),
                State::Attempted { .. } => None,
            })
    }

    /// The message `step` left, if it landed with one.
    #[must_use]
    pub fn message(&self, step: &Step) -> Option<&str> {
        self.facts(step)?
            .message
            .as_deref()
            .filter(|message| !message.is_empty())
    }

    /// The message of `part`: the post's for part 0, else the overflow
    /// chunk's.
    #[must_use]
    pub fn part(&self, part: u32) -> Option<&str> {
        match part {
            0 => self.message(&Step::Post),
            chunk => self.message(&Step::Chunk(chunk)),
        }
    }

    /// The message the overflow chunk `index` follows: the post's for the
    /// first chunk, else the chunk's before it.
    #[must_use]
    pub fn before(&self, index: u32) -> Option<&str> {
        match index.checked_sub(1).filter(|earlier| *earlier > 0) {
            None => self.message(&Step::Post),
            Some(earlier) => self.message(&Step::Chunk(earlier)),
        }
    }

    fn with(mut self, step: Step, state: State) -> Self {
        let landed = matches!(state, State::Landed { .. });
        self.records
            .retain(|record| record.step != step && !(landed && step.supersedes(&record.step)));
        let deleted = match step {
            Step::Delete(part) if landed => Some(part),
            _ => None,
        };
        match (deleted, &mut self.replacing) {
            (Some(part), Some(replacing)) => replacing.deleting.retain(|left| *left != part),
            (Some(_), None) => {}
            (None, _) => self.records.push(Record { step, state }),
        }
        self
    }

    pub(crate) fn state(&self, step: &Step) -> Option<&State> {
        self.records
            .iter()
            .find(|record| &record.step == step)
            .map(|record| &record.state)
    }
}

/// The steps a route's delivery asks of a destination with `features`, for an
/// announcement of `parts` parts, delivered to followers where it `follows`.
#[must_use]
pub fn steps(delivery: &Delivery, features: &Features, parts: u32, follows: bool) -> Vec<Step> {
    let mut steps = vec![Step::Post];
    if delivery.crosspost && features.crosspost {
        steps.push(Step::Crosspost);
    }
    if delivery.thread.is_some() && features.threads == Threads::FromMessage {
        steps.push(Step::OpenThread);
    }
    steps.extend((1..parts).map(Step::Chunk));
    if delivery.pin.is_some() {
        match features.pins {
            Pins::None => {}
            Pins::Many => steps.extend([Step::Pin, Step::Unpin]),
            Pins::One => steps.extend([Step::Unpin, Step::Pin]),
        }
    }
    if follows {
        steps.push(Step::Deliveries);
    }
    steps
}

/// A step to send, and whether to ask the destination first if an earlier run
/// already landed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// The step.
    pub step: Step,
    /// Whether an earlier attempt left it unknown.
    pub verify_first: bool,
}

/// What a destination answered to one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    /// The step landed, as these facts say.
    Landed(Facts),
    /// The destination asked to be asked again after this long.
    RetryAfter(jiff::SignedDuration),
    /// The destination refused the step, for this reason.
    Refused(String),
}

/// What a run is to do with one announcement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Every step landed; nothing is sent.
    Complete,
    /// Another run holds the announcement; nothing is sent by this one.
    Held {
        /// The run holding it.
        by: String,
        /// When the hold lapses.
        until: Timestamp,
    },
    /// The steps still to send, in order.
    Send(Vec<Planned>),
}

/// What `run` is to do at `now` with the announcement whose ledger entry is
/// `entry`, when the destination asks for the steps `wanted`.
#[must_use]
pub fn plan(entry: Option<&Entry>, wanted: &[Step], run: &str, now: Timestamp) -> Plan {
    let Some(entry) = entry else {
        return Plan::Send(
            wanted
                .iter()
                .map(|step| Planned {
                    step: step.clone(),
                    verify_first: false,
                })
                .collect(),
        );
    };
    if let Some(lease) = entry
        .lease
        .as_ref()
        .filter(|lease| lease.holder != run && lease.until > now)
    {
        return Plan::Held {
            by: lease.holder.clone(),
            until: lease.until,
        };
    }
    let remaining: Vec<Planned> = entry.pending(wanted).collect();
    if remaining.is_empty() {
        return Plan::Complete;
    }
    Plan::Send(remaining)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::key::{Identity, RouteId};
    use crate::profile::MentionStyle;
    use crate::route::{Pinning, Thread};

    #[test]
    fn an_entry_names_the_source_that_first_announced_it() {
        let gate = SourceName::new("gate");
        let entry = Entry::new(key()).through(None);
        assert_eq!(entry.source, None);
        let named = entry
            .through(Some(&gate))
            .through(Some(&SourceName::new("up")));
        assert_eq!(named.source, Some(gate));
    }

    fn key() -> Key {
        Key::derive(&RouteId::new("route"), &Identity::new("identity"))
    }

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_member_s_entry_names_its_group_shows_its_revision_and_sends_nothing() {
        let revision = crate::Revision::of(None, ["member"]);
        let entry = Entry::grouped(key(), "v1", revision.clone(), at("2026-11-17T10:00:00Z"));
        assert_eq!(entry.key, key());
        assert_eq!(entry.group.as_deref(), Some("v1"));
        assert_eq!(entry.revision, Some(revision));
        assert_eq!(entry.claimed, Some(at("2026-11-17T10:00:00Z")));
        assert_eq!(entry.records, Vec::<Record>::new());
        assert_eq!(entry.lease, None);
        let json = serde_json::to_value(&entry).unwrap();
        assert_eq!(json["group"], "v1");
        assert_eq!(serde_json::from_value::<Entry>(json).unwrap(), entry);
        assert!(
            serde_json::to_value(Entry::new(key()))
                .unwrap()
                .get("group")
                .is_none()
        );
    }

    fn discord() -> Features {
        Features {
            threads: Threads::FromMessage,
            crosspost: true,
            pins: Pins::Many,
            reads_back: true,
            edits: true,
            mentions: MentionStyle::Roles,
            people: false,
            interactions: true,
        }
    }

    fn everything() -> Delivery {
        Delivery {
            crosspost: true,
            thread: Some(Thread {
                name: "{{ event.title }}".to_owned(),
                archive_after: None,
                lock_after: None,
            }),
            pin: Some(Pinning::Markers),
            ..Delivery::default()
        }
    }

    fn sending(steps: &[Step]) -> Plan {
        Plan::Send(
            steps
                .iter()
                .map(|step| Planned {
                    step: step.clone(),
                    verify_first: false,
                })
                .collect(),
        )
    }

    #[test]
    fn a_step_s_message_and_the_one_a_chunk_follows_are_read_from_what_landed() {
        let sent = |message: &str| Facts {
            message: Some(message.to_owned()),
            ..Facts::default()
        };
        let entry = Entry::new(key())
            .landed(Step::Post, sent("post"))
            .landed(Step::Chunk(1), sent("one"))
            .landed(Step::Pin, Facts::default())
            .landed(Step::Crosspost, sent(""))
            .attempted(Step::Chunk(2), Timestamp::UNIX_EPOCH);
        assert_eq!(entry.message(&Step::Post), Some("post"));
        assert_eq!(entry.message(&Step::Crosspost), None);
        assert_eq!(entry.message(&Step::Pin), None);
        assert_eq!(entry.message(&Step::Chunk(2)), None);
        assert_eq!(entry.before(0), Some("post"));
        assert_eq!(entry.before(1), Some("post"));
        assert_eq!(entry.before(2), Some("one"));
        assert_eq!(entry.before(3), None);
    }

    #[test]
    fn a_full_delivery_on_a_destination_with_every_feature_takes_every_step_in_order() {
        let steps = steps(&everything(), &discord(), 3, true);
        assert_eq!(
            steps,
            [
                Step::Post,
                Step::Crosspost,
                Step::OpenThread,
                Step::Chunk(1),
                Step::Chunk(2),
                Step::Pin,
                Step::Unpin,
                Step::Deliveries,
            ]
        );
    }

    #[test]
    fn a_destination_holding_one_pin_unpins_before_it_pins() {
        let features = Features {
            pins: Pins::One,
            ..discord()
        };
        assert_eq!(
            steps(&everything(), &features, 1, false),
            [
                Step::Post,
                Step::Crosspost,
                Step::OpenThread,
                Step::Unpin,
                Step::Pin
            ]
        );
    }

    #[test]
    fn a_plain_delivery_of_one_part_only_posts() {
        assert_eq!(
            steps(&Delivery::default(), &discord(), 1, false),
            [Step::Post]
        );
    }

    #[test]
    fn a_feature_the_destination_lacks_is_no_step() {
        let features = Features {
            threads: Threads::Replies,
            crosspost: false,
            pins: Pins::None,
            ..discord()
        };
        assert_eq!(
            steps(&everything(), &features, 2, false),
            [Step::Post, Step::Chunk(1)]
        );
        let features = Features {
            threads: Threads::None,
            ..discord()
        };
        assert_eq!(
            steps(&everything(), &features, 1, false),
            [Step::Post, Step::Crosspost, Step::Pin, Step::Unpin]
        );
    }

    #[test]
    fn with_no_entry_every_step_is_sent() {
        let wanted = [Step::Post, Step::Crosspost];
        assert_eq!(
            plan(None, &wanted, "run", at("2026-10-31T12:00:00Z")),
            sending(&wanted)
        );
    }

    #[test]
    fn landed_steps_are_not_sent_again_and_attempted_ones_are_verified_first() {
        let entry = Entry::new(key())
            .landed(Step::Post, Facts::default())
            .attempted(Step::Crosspost, at("2026-10-31T12:00:00Z"));
        let wanted = [Step::Post, Step::Crosspost, Step::OpenThread];
        assert_eq!(
            plan(Some(&entry), &wanted, "run", at("2026-10-31T13:00:00Z")),
            Plan::Send(vec![
                Planned {
                    step: Step::Crosspost,
                    verify_first: true
                },
                Planned {
                    step: Step::OpenThread,
                    verify_first: false
                },
            ])
        );
    }

    #[test]
    fn every_step_landed_is_complete() {
        let entry = Entry::new(key()).landed(Step::Post, Facts::default());
        assert_eq!(
            plan(
                Some(&entry),
                &[Step::Post],
                "run",
                at("2026-10-31T12:00:00Z")
            ),
            Plan::Complete
        );
    }

    #[test]
    fn another_runs_live_lease_holds_the_announcement() {
        let entry = Entry::new(key()).claimed_by(
            "other",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:10:00Z"),
        );
        assert_eq!(
            plan(
                Some(&entry),
                &[Step::Post],
                "run",
                at("2026-10-31T12:05:00Z")
            ),
            Plan::Held {
                by: "other".to_owned(),
                until: at("2026-10-31T12:10:00Z")
            }
        );
    }

    #[test]
    fn a_run_renews_only_the_lease_it_holds() {
        let later = at("2026-10-31T12:30:00Z");
        let held = Entry::new(key()).claimed_by(
            "run",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:10:00Z"),
        );
        assert_eq!(
            held.clone()
                .renewed("run", later)
                .lease
                .map(|lease| lease.until),
            Some(later)
        );
        assert_eq!(held.clone().renewed("other", later), held);
        let released = held.released();
        assert_eq!(released.clone().renewed("run", later), released);
    }

    #[test]
    fn a_lapsed_lease_or_the_runs_own_holds_nothing() {
        let lapsed = Entry::new(key()).claimed_by(
            "other",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:10:00Z"),
        );
        assert_eq!(
            plan(
                Some(&lapsed),
                &[Step::Post],
                "run",
                at("2026-10-31T12:10:00Z")
            ),
            sending(&[Step::Post])
        );
        let own = Entry::new(key()).claimed_by(
            "run",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:10:00Z"),
        );
        assert_eq!(
            plan(Some(&own), &[Step::Post], "run", at("2026-10-31T12:05:00Z")),
            sending(&[Step::Post])
        );
    }

    #[test]
    fn an_entry_records_claims_attempts_and_landings() {
        let facts = Facts {
            message: Some("1".to_owned()),
            thread: Some("2".to_owned()),
            permalink: Some("https://discord.com/channels/3/4/1".to_owned()),
        };
        let entry = Entry::new(key())
            .claimed_by(
                "run",
                at("2026-10-31T12:00:00Z"),
                at("2026-10-31T12:10:00Z"),
            )
            .attempted(Step::Post, at("2026-10-31T12:00:00Z"));
        assert_eq!(entry.facts(&Step::Post), None);
        let entry = entry.landed(Step::Post, facts.clone());
        assert_eq!(entry.facts(&Step::Post), Some(&facts));
        assert_eq!(entry.facts(&Step::Pin), None);
        assert_eq!(entry.records.len(), 1);
        assert_eq!(
            entry.lease.as_ref().map(|lease| lease.holder.as_str()),
            Some("run")
        );
        assert_eq!(entry.released().lease, None);
    }

    #[test]
    fn an_entry_expires_once_no_run_has_claimed_it_since() {
        let claimed = Entry::new(key()).claimed_by(
            "run",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:10:00Z"),
        );
        assert!(claimed.expired(at("2026-10-31T12:00:01Z")));
        assert!(!claimed.expired(at("2026-10-31T12:00:00Z")));
        assert!(!Entry::new(key()).expired(at("2099-01-01T00:00:00Z")));
        let renewed = claimed.renewed("run", at("2026-11-01T00:00:00Z"));
        assert_eq!(renewed.claimed, Some(at("2026-10-31T12:00:00Z")));
    }

    #[test]
    fn an_entry_stands_by_its_lease_and_the_steps_it_wants_landed() {
        let now = at("2026-10-31T12:00:00Z");
        let held = Entry::new(key()).claimed_by(
            "run",
            at("2026-10-31T12:00:00Z"),
            at("2026-10-31T12:00:01Z"),
        );
        assert_eq!(held.standing(now), Standing::Announcing);
        let lapsed = Entry::new(key())
            .claimed_by("run", now, now)
            .wanting(&[Step::Post, Step::Pin])
            .landed(Step::Post, Facts::default())
            .attempted(Step::Pin, now);
        assert_eq!(
            lapsed.standing(now),
            Standing::Stopped {
                remaining: vec![Step::Pin]
            }
        );
        let done = lapsed.landed(Step::Pin, Facts::default()).released();
        assert_eq!(done.standing(now), Standing::Announced);
        assert_eq!(done.wanted, Some(vec![Step::Post, Step::Pin]));
    }

    #[test]
    fn an_entry_that_never_said_what_it_wants_stands_by_its_records() {
        let now = at("2026-10-31T12:00:00Z");
        let landed = Entry::new(key()).landed(Step::Post, Facts::default());
        assert_eq!(landed.standing(now), Standing::Announced);
        let attempted = landed.attempted(Step::Chunk(1), now);
        assert_eq!(
            attempted.standing(now),
            Standing::Stopped {
                remaining: vec![Step::Chunk(1)]
            }
        );
    }

    #[test]
    fn a_standing_reads_as_its_name_and_what_remains() {
        assert_eq!(
            serde_json::to_string(&Standing::Stopped {
                remaining: vec![Step::Post]
            })
            .unwrap(),
            r#"{"standing":"stopped","remaining":["post"]}"#
        );
        assert_eq!(
            serde_json::to_string(&Standing::Pending).unwrap(),
            r#"{"standing":"pending"}"#
        );
        assert_eq!(
            serde_json::to_string(&Standing::Passed).unwrap(),
            r#"{"standing":"passed"}"#
        );
    }

    #[test]
    fn an_entry_written_before_it_said_what_it_wants_still_reads() {
        let written = format!(r#"{{"key":"{}","records":[],"lease":null}}"#, key());
        assert_eq!(
            serde_json::from_str::<Entry>(&written).unwrap(),
            Entry::new(key())
        );
        let json = serde_json::to_string(&Entry::new(key())).unwrap();
        assert!(!json.contains("wanted"), "{json}");
    }

    #[test]
    fn an_entry_round_trips_through_json() {
        let entry = Entry::new(key())
            .claimed_by(
                "run",
                at("2026-10-31T12:00:00Z"),
                at("2026-10-31T12:10:00Z"),
            )
            .wanting(&[Step::Post, Step::Chunk(2)])
            .attempted(Step::Chunk(2), at("2026-10-31T12:00:00Z"))
            .landed(
                Step::Deliver("https://a.example/inbox".to_owned()),
                Facts::default(),
            );
        let json = serde_json::to_string(&entry).unwrap();
        assert_eq!(serde_json::from_str::<Entry>(&json).unwrap(), entry);
    }

    fn any_step() -> impl Strategy<Value = Step> {
        prop_oneof![
            Just(Step::Post),
            Just(Step::Crosspost),
            Just(Step::OpenThread),
            (1u32..5).prop_map(Step::Chunk),
            Just(Step::Pin),
            "[a-c]".prop_map(|inbox| Step::Deliver(format!("https://{inbox}.example/inbox"))),
        ]
    }

    proptest! {
        #[test]
        fn a_plan_sends_each_wanted_step_not_landed_once_and_in_order(
            wanted in proptest::collection::btree_set(any_step(), 0..8),
            landed in proptest::collection::vec(any::<bool>(), 8),
            attempted in proptest::collection::vec(any::<bool>(), 8),
        ) {
            let wanted: Vec<Step> = wanted.into_iter().collect();
            let mut entry = Entry::new(key());
            for (index, step) in wanted.iter().enumerate() {
                if attempted[index] {
                    entry = entry.attempted(step.clone(), at("2026-10-31T12:00:00Z"));
                }
                if landed[index] {
                    entry = entry.landed(step.clone(), Facts::default());
                }
            }
            let expected: Vec<Planned> = wanted
                .iter()
                .enumerate()
                .filter(|(index, _)| !landed[*index])
                .map(|(index, step)| Planned { step: step.clone(), verify_first: attempted[index] })
                .collect();
            let planned = plan(Some(&entry), &wanted, "run", at("2026-10-31T12:30:00Z"));
            if expected.is_empty() {
                prop_assert_eq!(planned, Plan::Complete);
            } else {
                prop_assert_eq!(planned, Plan::Send(expected));
            }
        }
    }
}
