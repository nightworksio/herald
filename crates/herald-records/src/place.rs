use crate::paths;

/// The most bytes a name is written with before its digest names it instead,
/// where its path may hold others: at most three, as every store takes a key
/// of 512 bytes (ADR-0159).
const MOST_AMONG: usize = 160;

/// The most bytes a name is written with before its digest names it instead,
/// where it is the only one in its path: a file's right in the directory of
/// its kind (ADR-0159).
const MOST_ALONE: usize = 320;

/// Where a record, or a directory of records, is kept: its path, and, where
/// a name in that path is its digest, the path holding the name written
/// out, which an earlier herald keeps the record at (ADR-0159).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    path: String,
    earlier: Option<String>,
}

impl Place {
    /// The place of the record whose path, each name in it written out, is
    /// `written`; also that of a record a listing found at `written`. A pull
    /// request's is written out whatever its length, as
    /// [`paths::pull`] says.
    pub(crate) fn record(written: impl Into<String>) -> Self {
        let written = written.into();
        let kind = paths::kind(&written);
        let named = written.strip_suffix(".json");
        let path = match named.and_then(|named| named.rsplit_once('/')) {
            Some((directory, file)) if kind != paths::PULLS => {
                let most = if directory == kind {
                    MOST_ALONE
                } else {
                    MOST_AMONG
                };
                format!(
                    "{}/{}.json",
                    directory_path(directory),
                    file_name((kind, most), file)
                )
            }
            _ => written.clone(),
        };
        Self::at(path, written)
    }

    /// The place of the directory whose path, each name in it written out,
    /// is `written`.
    pub(crate) fn directory(written: impl Into<String>) -> Self {
        let written = written.into();
        Self::at(directory_path(&written), written)
    }

    fn at(path: String, written: String) -> Self {
        let earlier = (path != written).then_some(written);
        Self { path, earlier }
    }

    /// The place of the record named `name`, written out, in this directory.
    pub(crate) fn holding(&self, name: &str) -> Self {
        let directory = self.earlier().unwrap_or(&self.path);
        Self::record(format!("{directory}/{name}.json"))
    }

    /// The place as an earlier herald knows it: its path written out alone.
    #[cfg(test)]
    pub(crate) fn written_out(&self) -> Self {
        Self {
            path: self.earlier().unwrap_or(&self.path).to_owned(),
            earlier: None,
        }
    }

    /// The path it is written at.
    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    /// The path an earlier herald keeps it at, where that is another.
    pub(crate) fn earlier(&self) -> Option<&str> {
        self.earlier.as_deref()
    }

    /// Every path it may be kept at: the earlier one first, so that what
    /// moves from it to the other meanwhile is met at one of them.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.earlier().into_iter().chain([self.path()])
    }
}

/// `name`, or where it is longer than `most` bytes `~~` and its digest. A
/// name writes two hex digits after each `~`, so no name written out starts
/// as a digest does.
fn bounded(name: &str, most: usize) -> String {
    if name.len() > most {
        format!("~~{}", herald_core::digest(name))
    } else {
        name.to_owned()
    }
}

fn directory_path(written: &str) -> String {
    let names: Vec<String> = written
        .split('/')
        .map(|name| bounded(name, MOST_AMONG))
        .collect();
    names.join("/")
}

/// The name of the file, without its `.json`, of the record of `kind` whose
/// name written out is `written`, at most `most` bytes of it. What a delivery's and a schedule's start
/// with up to the first `.`, and what a schedule's and an audit's end with
/// from the last, is bounded and stays.
fn file_name((kind, most): (&str, usize), written: &str) -> String {
    let start = match kind {
        paths::DELIVERIES | paths::SCHEDULES => written.find('.').map_or(0, |dot| dot + 1),
        _ => 0,
    };
    let (before, rest) = written.split_at(start);
    let end = match kind {
        paths::SCHEDULES | paths::AUDITS => rest.rfind('.').unwrap_or(rest.len()),
        _ => rest.len(),
    };
    let (name, after) = rest.split_at(end);
    format!("{before}{}{after}", bounded(name, most))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digested(name: &str) -> String {
        format!("~~{}", herald_core::digest(name))
    }

    fn of(path: &str, earlier: Option<&str>) -> Place {
        Place {
            path: path.to_owned(),
            earlier: earlier.map(ToOwned::to_owned),
        }
    }

    #[test]
    fn a_name_is_written_out_up_to_the_most_bytes_and_past_them_as_its_digest() {
        for (directory, most) in [
            ("latest", MOST_ALONE),
            ("published/feeds", MOST_AMONG),
            ("subscriptions/slack/p", MOST_AMONG),
        ] {
            let name = "n".repeat(most);
            let path = format!("{directory}/{name}.json");
            assert_eq!(Place::record(path.as_str()), of(&path, None));
            let past = format!("{name}n");
            let path = format!("{directory}/{past}.json");
            assert_eq!(
                Place::record(path.as_str()),
                of(
                    &format!("{directory}/{}.json", digested(&past)),
                    Some(&path)
                )
            );
        }
        let most = "n".repeat(MOST_AMONG);
        let path = format!("outbox/{most}");
        assert_eq!(Place::directory(path.as_str()), of(&path, None));
        let past = format!("{most}n");
        let path = format!("outbox/{past}");
        assert_eq!(
            Place::directory(path.as_str()),
            of(&format!("outbox/{}", digested(&past)), Some(&path))
        );
    }

    #[test]
    fn each_name_of_a_path_is_shortened_by_itself_and_its_directory_is_named_alike() {
        let long = "l".repeat(MOST_AMONG + 1);
        let directory = Place::directory(format!("subscriptions/slack/{long}"));
        let shortened = format!("subscriptions/slack/{}", digested(&long));
        assert_eq!(directory.path(), shortened);
        assert_eq!(
            directory.holding("ana"),
            of(
                &format!("{shortened}/ana.json"),
                Some(&format!("subscriptions/slack/{long}/ana.json"))
            )
        );
        assert_eq!(
            Place::directory("subscriptions/slack/p").holding(&long),
            of(
                &format!("subscriptions/slack/p/{}.json", digested(&long)),
                Some(&format!("subscriptions/slack/p/{long}.json"))
            )
        );
        let dotted = format!("{long}.json");
        assert_eq!(
            Place::directory(format!("cursors/{dotted}")).path(),
            format!("cursors/{}", digested(&dotted))
        );
    }

    #[test]
    fn what_stands_beside_a_name_in_a_file_s_name_stays_beside_its_digest() {
        let long = format!("a.b{}", "l".repeat(MOST_ALONE));
        for (before, after) in [
            ("deliveries/github.", ""),
            ("schedules/0f3a.", ".Archive"),
            ("audits/", ".2027-01-01"),
            ("keys/", ""),
        ] {
            let path = format!("{before}{long}{after}.json");
            assert_eq!(
                Place::record(path.as_str()),
                of(
                    &format!("{before}{}{after}.json", digested(&long)),
                    Some(&path)
                )
            );
        }
        for kind in ["deliveries", "schedules", "audits"] {
            let path = format!("{kind}/{}.json", "l".repeat(MOST_ALONE + 1));
            assert_ne!(Place::record(path.as_str()).path(), path, "{kind}");
        }
    }

    #[test]
    fn a_path_a_listing_finds_shortened_or_not_herald_s_is_the_place_it_was_found_at() {
        let long = "l".repeat(MOST_ALONE + 1);
        let shortened = Place::record(format!("keys/{long}.json"));
        assert_eq!(Place::record(shortened.path()), of(shortened.path(), None));
        for stray in [
            format!("keys/{long}"),
            format!("{long}.json"),
            format!("pulls/{long}.json"),
        ] {
            assert_eq!(Place::record(stray.as_str()), of(&stray, None));
        }
    }

    #[test]
    fn every_path_it_may_be_kept_at_is_named_the_earlier_one_first() {
        let long = format!("keys/{}.json", "l".repeat(MOST_ALONE + 1));
        let place = Place::record(long.as_str());
        let paths: Vec<&str> = place.paths().collect();
        assert_eq!(paths, [long.as_str(), place.path()]);
        assert_eq!(place.written_out(), of(&long, None));
        let short = Place::record("keys/k.json");
        assert_eq!(short.paths().collect::<Vec<_>>(), ["keys/k.json"]);
        assert_eq!(short.written_out(), short);
    }
}
