use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::check::Failure;
use crate::env::Secret;
use crate::herald::{Given, Herald, Place, Ran};

/// The repository the crafted release events are of: no repository
/// publishes them, so nothing on a forge is announced twice.
pub(crate) const REPOSITORY: &str = "nightworksio/herald-live";

/// The source every check's config announces the crafted events from.
pub(crate) const SOURCE: &str = r#"
[sources.live]
kind = "github"
repository = "nightworksio/herald-live"
"#;

/// The store the checks keep their records in where nothing else is under
/// test, and the secret their markers are keyed by.
const SQLITE: &str = r#"[store]
kind = "sqlite"
path = "herald.sqlite"

[markers]
key = { secret = "HERALD_MARKER_SECRET" }
"#;

/// The head of a config keeping records in SQLite and announcing from
/// [`SOURCE`].
pub(crate) fn records() -> String {
    format!("{SQLITE}{SOURCE}")
}

/// The destination every check's config posts through, by its name.
pub(crate) const DESTINATION: &str = "live";

/// A config below `head` (a store and the source `live`) announcing each
/// release on the route `route` through the destination [`DESTINATION`],
/// whose keys are `destination`, with the route's own keys `placed`.
pub(crate) fn config(head: &str, destination: &str, route: &str, placed: &str) -> String {
    format!(
        r#"version = 1

{head}
[destinations.{DESTINATION}]
{destination}
[templates.live]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"

[[routes]]
id = "{route}"
sources = ["live"]
kinds = ["release"]
destination = "{DESTINATION}"
template = "live"
{placed}"#
    )
}

/// The secret a store's records are sealed with, a key of the check's own.
pub(crate) const STORE_KEY: &str = "HERALD_STORE_KEY";

/// A marker secret of the check's own.
pub(crate) fn marker(stamp: &Stamp) -> Secret {
    Secret::made("HERALD_MARKER_SECRET", format!("{}-marker", stamp.word()))
}

/// The checks stamped so far in this process.
static STAMPED: AtomicU32 = AtomicU32::new(0);

/// What sets one check's posts apart from every other run's: the time it
/// began and its place among the checks of this process.
pub(crate) struct Stamp {
    millis: u64,
    count: u32,
}

impl Stamp {
    pub(crate) fn new() -> Self {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        Self {
            millis,
            count: STAMPED.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The milliseconds since the Unix epoch it was made at.
    pub(crate) fn millis(&self) -> u64 {
        self.millis
    }

    /// One word of letters and digits, as a search for it finds it whole.
    pub(crate) fn word(&self) -> String {
        format!("live{}n{}", self.millis, self.count)
    }

    /// The tag of the release the check announces.
    pub(crate) fn tag(&self) -> String {
        format!("v0.{}.{}", self.millis, self.count)
    }

    /// The release's page, as its posts link it.
    pub(crate) fn page(&self) -> String {
        format!(
            "https://github.com/{REPOSITORY}/releases/tag/{}",
            self.tag()
        )
    }
}

/// What a crafted release event says happened to the release.
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Published,
    Edited,
    Deleted,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Self::Published => "published",
            Self::Edited => "edited",
            Self::Deleted => "deleted",
        }
    }
}

/// Notes of `lines` paragraphs, each starting `<lead> <n>`, long enough
/// together to overflow a destination's first message where `lines` is
/// large.
pub(crate) fn notes(lead: &str, lines: usize) -> String {
    (0..lines)
        .map(|line| format!("{lead} {line} {}", "word ".repeat(40).trim_end()))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The release event GitHub would send for `stamp`'s release on `action`,
/// its name the stamp's word and its notes `notes`.
pub(crate) fn payload(stamp: &Stamp, action: Action, notes: &str) -> String {
    let (owner, name) = REPOSITORY
        .split_once('/')
        .unwrap_or((REPOSITORY, REPOSITORY));
    json!({
        "action": action.name(),
        "release": {
            "tag_name": stamp.tag(),
            "name": stamp.word(),
            "body": notes,
            "html_url": stamp.page(),
            "draft": false,
            "prerelease": false,
            "published_at": jiff::Timestamp::now().to_string(),
        },
        "repository": {
            "id": 1,
            "name": name,
            "full_name": REPOSITORY,
            "html_url": format!("https://github.com/{REPOSITORY}"),
            "owner": { "login": owner },
        },
    })
    .to_string()
}

/// `herald announce --from github` in `place`, as a GitHub Actions run of
/// [`REPOSITORY`] would run it for `stamp`'s release on `action`, given
/// `given` beside the run's own variables.
pub(crate) fn announce(
    herald: &Herald,
    place: &Place,
    (stamp, action, notes): (&Stamp, Action, &str),
    given: &[Given<'_>],
) -> Result<Ran, Failure> {
    let file = place.write(
        &format!("{}.json", action.name()),
        &payload(stamp, action, notes),
    )?;
    let file = file.to_string_lossy().into_owned();
    let mut all = vec![
        Given::Var("GITHUB_ACTIONS", "true"),
        Given::Var("GITHUB_REPOSITORY", REPOSITORY),
        Given::Var("GITHUB_EVENT_NAME", "release"),
        Given::Var("GITHUB_EVENT_PATH", &file),
    ];
    all.extend(given.iter().copied());
    herald
        .run(place, &["announce", "--from", "github"], &all)?
        .succeeded(&format!(
            "announcing the release {} {}",
            stamp.tag(),
            action.name()
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_stamps_differ() {
        let (first, second) = (Stamp::new(), Stamp::new());
        assert_ne!(first.word(), second.word());
        assert_ne!(first.tag(), second.tag());
        assert!(first.word().chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn a_payload_names_its_release_and_action() {
        let stamp = Stamp {
            millis: 7,
            count: 2,
        };
        let payload: serde_json::Value =
            serde_json::from_str(&payload(&stamp, Action::Edited, "notes")).unwrap();
        assert_eq!(payload["action"], "edited");
        assert_eq!(payload["release"]["tag_name"], "v0.7.2");
        assert_eq!(payload["release"]["name"], "live7n2");
        assert_eq!(payload["release"]["body"], "notes");
        assert_eq!(
            payload["release"]["html_url"],
            "https://github.com/nightworksio/herald-live/releases/tag/v0.7.2"
        );
        assert_eq!(payload["repository"]["full_name"], REPOSITORY);
    }

    #[test]
    fn notes_lead_each_paragraph() {
        let notes = notes("Line", 2);
        assert!(notes.starts_with("Line 0 word"));
        assert!(notes.contains("\n\nLine 1 word"));
    }
}
