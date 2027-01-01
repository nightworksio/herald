use herald_core::{
    DestinationName, Escaping, Hold, Key, RouteId, Schedule, SourceName, Subscription,
};
use herald_ports::Outboxed;
use jiff::Timestamp;

use crate::place::Place;

/// A name as one segment of a path: letters, digits, `.`, `_` and `-` kept,
/// and every other byte written as `~` and its two hex digits. A [`Place`]
/// writes one that is too long as its digest.
const NAME: Escaping = Escaping {
    keeps: |byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte),
    mark: '~',
    upper: false,
};

pub(crate) fn segment(name: &str) -> String {
    NAME.escape(name)
}

/// The kind of record at or under `path`, as herald's log counts it: its
/// first segment, a file's without its `.json`.
pub(crate) fn kind(path: &str) -> &str {
    let first = path.split_once('/').map_or(path, |(first, _)| first);
    first.strip_suffix(".json").unwrap_or(first)
}

/// Each directory at the root that a record's path starts with.
pub(crate) const DIRECTORIES: [&str; 34] = [
    ACTIVITY,
    "actions",
    "approve-tokens",
    AUDITS,
    BASES,
    "chats",
    CODEOWNERS,
    "cursors",
    DECISIONS,
    DELIVERIES,
    "flights",
    "gestures",
    "inboxes",
    KEYS,
    LATEST,
    LEDGER,
    "left",
    "listings",
    NOTES,
    "offers",
    "outbox",
    "peers",
    PENDING,
    "pins",
    "positions",
    "published",
    PULLS,
    "reconciled",
    "rules",
    SCHEDULES,
    "snoozes",
    "subscriptions",
    "tokens",
    "windows",
];

/// Each record kept at the root, in no directory.
pub(crate) const ALONE: [&str; 3] = [STANDINGS, RECALLS, LINK_KEY];

pub(crate) const LEDGER: &str = "ledger";

pub(crate) fn entry(key: &Key) -> Place {
    Place::record(format!("{LEDGER}/{key}.json"))
}

/// The directory of every delivery of `key` to a follower's inbox.
pub(crate) fn inboxes(key: &Key) -> Place {
    Place::directory(format!("inboxes/{key}"))
}

/// Where the delivery of `key` to `inbox` is kept: under the inbox's
/// digest, so a long inbox URL makes no long path.
pub(crate) fn inbox(key: &Key, inbox: &str) -> Place {
    inboxes(key).holding(&herald_core::digest(inbox))
}

pub(crate) fn cursor(source: &SourceName) -> Place {
    Place::record(format!("cursors/{}.json", segment(source.as_str())))
}

/// The directory of every member of the owner source `source`.
pub(crate) fn members(source: &SourceName) -> Place {
    Place::directory(format!("cursors/{}", segment(source.as_str())))
}

/// Where the member of `source` whose forge id is `id` is kept, with its
/// cursor.
pub(crate) fn member(source: &SourceName, id: &str) -> Place {
    members(source).holding(&segment(id))
}

pub(crate) const PENDING: &str = "pending";

/// Where the events `hold` holds back are kept: under its digest.
pub(crate) fn pending(hold: &Hold) -> Place {
    Place::record(format!("{PENDING}/{}.json", hold.digest()))
}

pub(crate) fn token(name: &str) -> Place {
    Place::record(format!("tokens/{}.json", segment(name)))
}

/// Where the key set the instance last published is kept.
pub(crate) const PUBLISHED_KEYS: &str = "published/keys.json";

/// Where the static signed log the instance last wrote is kept.
pub(crate) const PUBLICATION: &str = "published/log.json";

/// Where the envelopes the feed of `destination` lists are kept.
pub(crate) fn feed(destination: &DestinationName) -> Place {
    Place::record(format!(
        "published/feeds/{}.json",
        segment(destination.as_str())
    ))
}

/// Where the key set the peer `peer` last handed over to is kept.
pub(crate) fn peer_keys(peer: &str) -> Place {
    Place::record(format!("peers/{}.json", segment(peer)))
}

/// The directory of what every peer asked, by day.
pub(crate) const AUDITS: &str = "audits";

/// Where what `peer` asked on `day` is kept: in one directory with every
/// other peer's days, which a peer's name, holding no `.`, keeps apart.
pub(crate) fn audit(peer: &str, day: &str) -> Place {
    Place::record(format!("{AUDITS}/{}.{day}.json", segment(peer)))
}

/// The day the audit kept at `path` is of, where it is one.
pub(crate) fn audit_day(path: &str) -> Option<&str> {
    path.strip_prefix(AUDITS)?
        .strip_prefix('/')?
        .strip_suffix(".json")?
        .rsplit_once('.')
        .map(|(_, day)| day)
}

/// The directory of what herald did, by day (ADR-0099).
pub(crate) const ACTIVITY: &str = "activity";

/// Where what herald did on `day` is kept.
pub(crate) fn activity(day: &str) -> Place {
    Place::record(format!("{ACTIVITY}/{day}.json"))
}

/// The day the activity kept at `path` is of, where it is one.
pub(crate) fn activity_day(path: &str) -> Option<&str> {
    path.strip_prefix(ACTIVITY)?
        .strip_prefix('/')?
        .strip_suffix(".json")
        .filter(|day| !day.contains('/'))
}

/// Where the window of `peer`'s rate is kept.
pub(crate) fn window(peer: &str) -> Place {
    Place::record(format!("windows/{}.json", segment(peer)))
}

/// Where how each source stood after its last poll is kept (ADR-0125).
pub(crate) const STANDINGS: &str = "standings.json";

pub(crate) fn listing(source: &SourceName) -> Place {
    Place::record(format!("listings/{}.json", segment(source.as_str())))
}

pub(crate) const SCHEDULES: &str = "schedules";

pub(crate) fn schedule(schedule: &Schedule) -> Place {
    Place::record(format!(
        "{SCHEDULES}/{}.{}.{:?}.json",
        schedule.key,
        segment(&schedule.thread),
        schedule.chore
    ))
}

pub(crate) fn subscribers(destination: &DestinationName, project: &str) -> Place {
    Place::directory(format!(
        "subscriptions/{}/{}",
        segment(destination.as_str()),
        segment(project)
    ))
}

pub(crate) fn subscribed(subscription: &Subscription) -> Place {
    subscribers(&subscription.destination, &subscription.project)
        .holding(&segment(&subscription.subscriber))
}

pub(crate) const DELIVERIES: &str = "deliveries";

pub(crate) fn delivery(namespace: &str, id: &str) -> Place {
    Place::record(format!("{DELIVERIES}/{namespace}.{}.json", segment(id)))
}

pub(crate) const NOTES: &str = "notes";

pub(crate) fn note(key: &Key) -> Place {
    Place::record(format!("{NOTES}/{key}.json"))
}

/// The directory of `actor`'s outbox: one record per Note, named so that
/// names sort as the Notes were published.
pub(crate) fn outbox(actor: &str) -> Place {
    Place::directory(format!("outbox/{}", segment(actor)))
}

/// Where `actor`'s outbox lists the Note of `key`, published at `at`.
pub(crate) fn outboxed(actor: &str, at: Timestamp, key: &Key) -> Place {
    outbox(actor).holding(&Outboxed::name(at, key))
}

/// The name an outbox lists at `path`, without its directory or `.json`.
pub(crate) fn outboxed_name(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?.strip_suffix(".json")?;
    Some(name.to_owned())
}

pub(crate) const LATEST: &str = "latest";

pub(crate) fn latest(project: &str) -> Place {
    Place::record(format!("{LATEST}/{}.json", segment(project)))
}

pub(crate) const KEYS: &str = "keys";

pub(crate) fn key(id: &str) -> Place {
    Place::record(format!("{KEYS}/{}.json", segment(id)))
}

pub(crate) fn pin(route: &RouteId) -> Place {
    Place::record(format!("pins/{}.json", segment(route.as_str())))
}

pub(crate) const DECISIONS: &str = "decisions";

pub(crate) fn decision(key: &herald_core::Key) -> Place {
    Place::record(format!("{DECISIONS}/{key}.json"))
}

pub(crate) const PULLS: &str = "pulls";

/// Where the pull request keyed `key` is kept: every pull request in one
/// directory, its key written as one segment, so a repository's pull
/// requests share the start [`repository_pulls`] gives. That start would be
/// lost in a digest, so the key is written out whatever its length: a
/// host, an id its forge drew and a number, which are each bounded.
pub(crate) fn pull(key: &herald_core::PullKey) -> Place {
    Place::record(format!("{PULLS}/{}.json", segment(&key.to_string())))
}

/// The start of the path of every pull request of `repository` kept.
pub(crate) fn repository_pulls(repository: &herald_core::RepositoryKey) -> String {
    format!("{PULLS}/{}", segment(&format!("{repository}/")))
}

pub(crate) const CODEOWNERS: &str = "codeowners";

/// The most bytes a kept CODEOWNERS file's segment is written with before
/// its digest names it instead (ADR-0076).
const MOST_NAMED: usize = 128;

/// Where the CODEOWNERS file keyed `key` is kept: every file in one
/// directory, its source, repository and branch written as one segment,
/// or past [`MOST_NAMED`] bytes as that segment's digest, which holds no
/// `~` where the segment holds two.
pub(crate) fn codeowners(key: &herald_core::CodeownersKey) -> Place {
    let reference = key
        .reference
        .as_ref()
        .map_or_else(String::new, |reference| format!("@{reference}"));
    let named = segment(&format!(
        "{}\n{}\n{reference}",
        key.source.as_str(),
        key.repository
    ));
    if named.len() > MOST_NAMED {
        return Place::record(format!("{CODEOWNERS}/{}.json", herald_core::digest(&named)));
    }
    Place::record(format!("{CODEOWNERS}/{named}.json"))
}

pub(crate) const BASES: &str = "bases";

/// Where the base branch keyed `key` is kept: every branch in one
/// directory, its source, repository and branch written as one segment,
/// or past [`MOST_NAMED`] bytes as that segment's digest (ADR-0083).
pub(crate) fn base(key: &herald_core::BaseKey) -> Place {
    let named = segment(&format!(
        "{}\n{}\n{}",
        key.source.as_str(),
        key.repository,
        key.branch
    ));
    if named.len() > MOST_NAMED {
        return Place::record(format!("{BASES}/{}.json", herald_core::digest(&named)));
    }
    Place::record(format!("{BASES}/{named}.json"))
}

/// Where the reconcile of `source` stands.
pub(crate) fn reconciled(source: &SourceName) -> Place {
    Place::record(format!("reconciled/{}.json", segment(source.as_str())))
}

/// Where the names of the reports whose living posts were sent advisories
/// are kept (ADR-0067).
pub(crate) const RECALLS: &str = "recalls.json";

/// Where the key the status page's links are signed under is kept
/// (ADR-0099).
pub(crate) const LINK_KEY: &str = "link-key.json";

/// Where the record of the re-run of the run `key` is kept: every re-run
/// in one directory, its key written as one segment (ADR-0068).
pub(crate) fn action(key: &herald_core::RunKey) -> Place {
    Place::record(format!("actions/{}.json", segment(&key.to_string())))
}

/// Where the record of the gesture `key` that queued a pull request is
/// kept: every gesture in one directory, its key written as one segment
/// (ADR-0087).
pub(crate) fn gesture(key: &herald_core::merging::GestureKey) -> Place {
    Place::record(format!("gestures/{}.json", segment(&key.to_string())))
}

/// Where the record of the last time the pull request `key` left herald's
/// own queue is kept: every pull request in one directory, its key written
/// as one segment (ADR-0087).
pub(crate) fn left(key: &herald_core::merging::LeftKey) -> Place {
    Place::record(format!("left/{}.json", segment(&key.to_string())))
}

/// Where the record of the pull request herald's own queue has in flight
/// on the branch `key` is kept: every branch in one directory, its key
/// written as one segment (ADR-0087).
pub(crate) fn flight(key: &herald_core::merging::FlightKey) -> Place {
    Place::record(format!("flights/{}.json", segment(&key.to_string())))
}

/// Where the offer `id` is kept: every offer in one directory, its id, of
/// base64url characters alone, as the file's name (ADR-0098).
pub(crate) fn offer(id: &herald_core::OfferId) -> Place {
    Place::record(format!("offers/{id}.json"))
}

/// Where the chat gestures of the repository `key` are kept: every
/// repository's in one directory, its key written as one segment
/// (ADR-0098).
pub(crate) fn chat_marks(key: &herald_core::merging::ChatKey) -> Place {
    Place::record(format!("chats/{}.json", segment(&key.to_string())))
}

/// Where the entries the rules made in the repository `key` are kept:
/// every repository's in one directory, its key written as one segment
/// (ADR-0124).
pub(crate) fn rule_marks(key: &herald_core::merging::ChatKey) -> Place {
    Place::record(format!("rules/{}.json", segment(&key.to_string())))
}

/// Where the snooze `key` of a rule's nudges of a pull request is kept:
/// every snooze in one directory, its key written as one segment
/// (ADR-0098).
pub(crate) fn snoozed(key: &herald_core::SnoozeKey) -> Place {
    Place::record(format!("snoozes/{}.json", segment(&key.to_string())))
}

/// Where the Approve token `key` is kept: every one in one directory, its
/// key written as one segment (ADR-0110).
pub(crate) fn approve_token(key: &herald_core::ApproveTokenKey) -> Place {
    Place::record(format!("approve-tokens/{}.json", segment(&key.to_string())))
}

pub(crate) fn position(destination: &DestinationName) -> Place {
    Place::record(format!("positions/{}.json", segment(destination.as_str())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The path of `place`, which has no earlier one.
    fn written(place: &Place) -> String {
        assert_eq!(place.earlier(), None);
        place.path().to_owned()
    }

    #[test]
    fn a_record_s_kind_is_its_first_segment_and_a_file_s_without_its_json() {
        assert_eq!(kind("ledger/k.json"), "ledger");
        assert_eq!(kind("cursors/s/m.json"), "cursors");
        assert_eq!(kind(AUDITS), "audits");
        assert_eq!(kind(activity("2026-11-29").path()), "activity");
        assert_eq!(
            activity_day(activity("2026-11-29").path()),
            Some("2026-11-29")
        );
        for other in [
            "activity/a/b.json",
            "activity/day",
            "audits/day.json",
            "activity",
        ] {
            assert_eq!(activity_day(other), None, "{other}");
        }
        assert_eq!(kind(RECALLS), "recalls");
        assert_eq!(kind(LINK_KEY), "link-key");
        assert_eq!(kind(PUBLISHED_KEYS), "published");
    }

    #[test]
    fn a_name_becomes_one_safe_segment() {
        assert_eq!(segment("php-mutation-gate_1.0"), "php-mutation-gate_1.0");
        assert_eq!(segment("a/b c~"), "a~2fb~20c~7e");
        assert_eq!(segment("é"), "~c3~a9");
    }

    #[test]
    fn a_codeowners_file_is_kept_by_source_repository_and_branch_each_apart() {
        let key = |source: &str, repository: &str, reference: Option<&str>| {
            written(&codeowners(&herald_core::CodeownersKey {
                source: SourceName::new(source),
                repository: repository.to_owned(),
                reference: reference.map(str::to_owned),
            }))
        };
        assert_eq!(
            key("s", "o/r", Some("main")),
            "codeowners/s~0ao~2fr~0a~40main.json"
        );
        assert_eq!(key("s", "o/r", None), "codeowners/s~0ao~2fr~0a.json");
        assert_ne!(key("s", "o/r", Some("")), key("s", "o/r", None));
        assert_ne!(key("s/o", "r", None), key("s", "o/r", None));
    }

    #[test]
    fn a_base_branch_is_kept_by_source_repository_and_branch_and_past_the_most_bytes_by_digest() {
        let key = |branch: &str| {
            written(&base(&herald_core::BaseKey {
                source: SourceName::new("s"),
                repository: "o/r".to_owned(),
                branch: branch.to_owned(),
            }))
        };
        assert_eq!(key("main"), "bases/s~0ao~2fr~0amain.json");
        let start = segment("s\no/r\n");
        let most = "a".repeat(MOST_NAMED - start.len());
        assert_eq!(key(&most), format!("bases/{start}{most}.json"));
        let past = format!("{most}a");
        assert_eq!(
            key(&past),
            format!(
                "bases/{}.json",
                herald_core::digest(&format!("{start}{past}"))
            )
        );
    }

    #[test]
    fn a_codeowners_file_named_past_the_most_bytes_is_kept_by_its_digest() {
        let key = |reference: &str| {
            written(&codeowners(&herald_core::CodeownersKey {
                source: SourceName::new("s"),
                repository: "o/r".to_owned(),
                reference: Some(reference.to_owned()),
            }))
        };
        let start = segment("s\no/r\n@");
        let most = "a".repeat(MOST_NAMED - start.len());
        assert_eq!(key(&most), format!("codeowners/{start}{most}.json"));
        let past = format!("{most}a");
        let named = format!("{start}{past}");
        assert_eq!(
            key(&past),
            format!("codeowners/{}.json", herald_core::digest(&named))
        );
        let long = "ü".repeat(200);
        assert_eq!(
            key(&long),
            format!(
                "codeowners/{}.json",
                herald_core::digest(&segment(&format!("s\no/r\n@{long}")))
            )
        );
        assert_ne!(key(&long), key(&"ö".repeat(200)));
    }

    /// A record of each kind, `long` every name in it that nothing bounds.
    fn named(long: &str) -> Vec<Place> {
        let long = long.to_owned();
        let (source, destination) = (SourceName::new(&long), DestinationName::new(&long));
        let key = Key::derive(&RouteId::new(&long), &herald_core::Identity::new(&long));
        let (api, repository) = (long.clone(), long.clone());
        let chat = herald_core::merging::ChatKey { api, repository };
        let gesture = herald_core::merging::GestureKey {
            api: long.clone(),
            repository: long.clone(),
            number: u64::MAX,
            gesture: u64::MAX,
            made: herald_core::merging::Made::Rule,
        };
        vec![
            entry(&key),
            inbox(&key, &long),
            cursor(&source),
            member(&source, &long),
            pending(&Hold::Tag {
                source: source.clone(),
                identity: herald_core::Identity::new(&long),
            }),
            token(&long),
            Place::record(PUBLISHED_KEYS),
            Place::record(PUBLICATION),
            feed(&destination),
            peer_keys(&long),
            audit(&long, "2027-01-01"),
            activity("2027-01-01"),
            window(&long),
            Place::record(STANDINGS),
            listing(&source),
            schedule(&Schedule {
                key,
                route: RouteId::new(&long),
                thread: long.clone(),
                chore: herald_core::Chore::Archive,
                due: Timestamp::UNIX_EPOCH,
            }),
            subscribed(&Subscription {
                destination: destination.clone(),
                project: long.clone(),
                subscriber: long.clone(),
                inbox: None,
                pending: None,
            }),
            delivery("gitlab", &long),
            note(&key),
            outboxed(&long, Timestamp::UNIX_EPOCH, &key),
            latest(&long),
            super::key(&long),
            pin(&RouteId::new(&long)),
            decision(&key),
            pull(&bounded_pull()),
            codeowners(&herald_core::CodeownersKey {
                source: source.clone(),
                repository: long.clone(),
                reference: Some(long.clone()),
            }),
            base(&herald_core::BaseKey {
                source: source.clone(),
                repository: long.clone(),
                branch: long.clone(),
            }),
            reconciled(&source),
            Place::record(RECALLS),
            Place::record(LINK_KEY),
            action(&herald_core::RunKey {
                api: long.clone(),
                repository: long.clone(),
                run: long.clone(),
                job: long.clone(),
                head: long.clone(),
            }),
            left(&gesture.pull()),
            self::gesture(&gesture),
            flight(&herald_core::merging::FlightKey {
                api: long.clone(),
                repository: long.clone(),
                branch: long.clone(),
            }),
            offer(&herald_core::OfferId::drawn([0xff; 16])),
            chat_marks(&chat),
            rule_marks(&chat),
            snoozed(&herald_core::SnoozeKey {
                rule: long.clone(),
                host: long.clone(),
                repository: long.clone(),
                number: u64::MAX,
            }),
            approve_token(&herald_core::ApproveTokenKey {
                source: long.clone(),
                person: long,
            }),
            position(&destination),
        ]
    }

    /// The pull request of the longest key: a host as long as DNS takes one
    /// with its port, and the greatest id and number a forge could give.
    fn bounded_pull() -> herald_core::PullKey {
        herald_core::PullKey {
            repository: herald_core::RepositoryKey {
                host: format!("{}:65535", "h".repeat(253)),
                id: u64::MAX.to_string(),
            },
            number: u64::MAX,
        }
    }

    #[test]
    fn a_record_of_any_name_is_kept_at_a_key_every_store_takes() {
        let written_out = "n".repeat(160);
        let places = named(&written_out);
        let alone = named(&"n".repeat(320));
        let digested = named(&"\u{1f4e6}".repeat(3000));
        for place in places.iter().chain(&alone).chain(&digested) {
            let key = ["herald"].into_iter().chain(place.path().split('/'));
            let bytes: usize = key.map(|part| part.len() + 1).sum();
            assert!(bytes <= 512, "{bytes} bytes: {}", place.path());
        }
        let subscribed = format!("/{written_out}/{written_out}/{written_out}.json");
        assert!(
            places
                .iter()
                .any(|place| place.path().ends_with(&subscribed))
        );
        assert!(alone.contains(&latest(&"n".repeat(320))));
        assert_eq!(latest(&"n".repeat(320)).earlier(), None);
        let mut kinds: Vec<&str> = places.iter().map(|place| kind(place.path())).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let alone = ALONE.map(kind);
        let mut every: Vec<&str> = DIRECTORIES.into_iter().chain(alone).collect();
        every.sort_unstable();
        assert_eq!(kinds, every);
    }

    #[test]
    fn a_pull_request_s_path_starts_as_its_repository_s_do_and_is_written_out() {
        let key = bounded_pull();
        let place = pull(&key);
        assert_eq!(place.earlier(), None);
        assert!(place.path().starts_with(&repository_pulls(&key.repository)));
    }

    #[test]
    fn a_record_is_named_by_its_kind_and_the_day_it_is_of_whatever_its_name() {
        let audited = audit(&"p".repeat(500), "2027-01-01");
        assert!(audited.earlier().is_some());
        assert_eq!(audit_day(audited.path()), Some("2027-01-01"));
        let key = Key::derive(&RouteId::new("r"), &herald_core::Identity::new("i"));
        let listed = outboxed(&"a".repeat(500), Timestamp::UNIX_EPOCH, &key);
        assert!(listed.earlier().is_some());
        assert_eq!(
            outboxed_name(listed.path()),
            Some(Outboxed::name(Timestamp::UNIX_EPOCH, &key))
        );
    }
}
