//! What a run did, in words: each announcement, poll, chore and job, as
//! every driver says it.

mod merging;

pub use merging::{queue_lines, stepped};

use std::collections::BTreeSet;

use herald_config::Level;
use herald_core::{Chore, Identity, Printed, Schedule, Signal, Step};
use herald_flows::{
    Announced, Chored, Did, FollowError, Followed, Fresh, Housekept, HousekeptSchedule, Interacted,
    Job, Outcome, Pressing, Remembered, Stop, Sweep, Swept, Withheld, Worked,
};
use herald_ports::{Noted, Stored};
use jiff::Timestamp;

use crate::Told;

/// How grave a round is whose cursor `remembered` says where it stands:
/// one a route stopped or the run's limit cut short is offered again, and
/// one not remembered failed.
const fn standing(remembered: &Remembered) -> Level {
    match remembered {
        Remembered::Advanced => Level::Info,
        Remembered::Kept | Remembered::Limited(_) => Level::Warn,
        Remembered::Failed(_) => Level::Error,
    }
}

/// How grave a stop is: one at the run's limit hands what is left to the
/// next run, and any other failed (ADR-0133).
const fn stopping(stop: &Stop) -> Level {
    match stop {
        Stop::Limit(_) => Level::Warn,
        _ => Level::Error,
    }
}

/// The warning that an entry of what a run did could not be kept in the
/// activity record, for `why` (ADR-0099).
#[must_use]
pub fn unkept(why: &str) -> Told {
    Told::warn(format!(
        "herald could not keep what this run did in its activity record, so herald status does not show it: {why}"
    ))
}

/// What a run read of `config`, as counts and the store's kind alone, so
/// nothing a private repository holds is named.
#[must_use]
pub fn configured(config: &herald_config::Config) -> Told {
    Told::debug(format!(
        "herald read its config: sources {}, routes {}, destinations {}, store {}",
        config.sources.len(),
        config.routes.len(),
        config.destinations.len(),
        config.store.kind()
    ))
}

/// What must hold of where `config` keeps its records that herald cannot
/// see, where its store names anything, for a run to say as it starts.
#[must_use]
pub fn needing(config: &herald_config::Config) -> Option<Told> {
    config.store.needs().map(Told::info)
}

/// What a run heard as it went, as a `debug` line: a request by its
/// method, host, answer and time, never its path or query; a route that
/// passed over an event of a public repository by the key of its filter
/// that did (ADR-0089).
#[must_use]
pub fn noted(noted: &Noted) -> Told {
    match noted {
        Noted::Request(requested) => {
            let method = requested.method.as_str();
            let host = &requested.authority;
            let took = requested.took.as_millis();
            Told::debug(match requested.status {
                Some(status) => format!("{method} {host}: {status} in {took} ms"),
                None => format!("{method} {host}: no answer, after {took} ms"),
            })
        }
        Noted::Passing(passed) => Told::debug(format!(
            "{} {}: the route {} passed it over by its {}",
            passed.source.as_str(),
            passed.event,
            passed.route.as_str(),
            passed.by.key()
        )),
    }
}

/// How many events a source's cursor remembers seeing once polled, as a
/// `debug` line.
fn remembering(source: &str, remembers: usize) -> Told {
    Told::debug(format!("{source}: seen and remembered: {remembers}"))
}

/// What a run's store read and wrote, by the kind of record, as a `debug`
/// line (ADR-0089).
#[must_use]
pub fn stored(stored: &Stored) -> Told {
    let records: Vec<String> = stored
        .records
        .iter()
        .map(|(kind, touched)| format!("{kind} read {}, written {}", touched.reads, touched.writes))
        .collect();
    let did = if records.is_empty() {
        "no record read or written".to_owned()
    } else {
        records.join("; ")
    };
    Told::debug(format!("store {}: {did}", stored.store))
}

/// What a report or rule announced for its `window`, its view showing
/// `shown` of the `pulls` open pull requests it read, its events named as
/// `printed` says.
fn reported(
    (source, printed): (&str, Printed),
    (window, pulls, shown): (&Identity, usize, usize),
    announced: &[Fresh],
    cursor: &Remembered,
) -> Vec<Told> {
    let tail = match cursor {
        Remembered::Advanced => String::new(),
        Remembered::Kept => {
            "; a route stopped, so the next round reports the window again".to_owned()
        }
        Remembered::Failed(stop) => format!(
            "; the window is not remembered: {}. The next round reports it again",
            why(stop)
        ),
        Remembered::Limited(stop) => format!(
            "; the run's limit came first: {}. The next round reports the window again",
            why(stop)
        ),
    };
    let mut lines = vec![Told::at(
        standing(cursor),
        format!(
            "{source}: {} shows {shown} of the {pulls} open pull requests read{tail}",
            window.as_str()
        ),
    )];
    lines.extend(freshly((source, printed), announced));
    lines
}

/// What a poll of one source found and announced, as a log that may be
/// read in public says it: a private or internal repository's event named
/// only as private.
#[must_use]
pub fn polled(swept: &Swept) -> Vec<Told> {
    polled_as(swept, Printed::Withheld)
}

/// What a poll of one source found and announced, its events named as
/// `printed` says (ADR-0080).
#[must_use]
pub fn polled_as(swept: &Swept, printed: Printed) -> Vec<Told> {
    let source = match &swept.member {
        Some(member) => format!("{} {member}", swept.source.as_str()),
        None => swept.source.as_str().to_owned(),
    };
    swept_as(&source, &swept.outcome, printed)
}

/// What a poll's line of `source` opens with, on the source's `first`
/// poll or the first of each signal `begun` names, where it found `found`
/// and announced `new`.
fn polled_head(
    source: &str,
    (first, begun): (bool, &BTreeSet<Signal>),
    (found, new): (usize, usize),
) -> String {
    if first {
        format!("{source}: first poll found {found}; {new} announced, as backfill asks")
    } else if begun.is_empty() {
        format!("{source}: {found} found, {new} new")
    } else {
        let names: Vec<&str> = begun.iter().map(|signal| signal.name()).collect();
        format!(
            "{source}: {found} found, {new} new; first poll of {}, whose events are announced as backfill asks",
            names.join(", ")
        )
    }
}

/// What a poll's line says of its cursor, as `cursor` says it was
/// remembered.
fn polled_tail(cursor: &Remembered) -> String {
    match cursor {
        Remembered::Advanced => String::new(),
        Remembered::Kept => "; a route stopped, so the next poll offers them again".to_owned(),
        Remembered::Failed(stop) => format!(
            "; the cursor stays where it was: {}. The next poll offers them again",
            why(stop)
        ),
        Remembered::Limited(stop) => format!(
            "; the run's limit came before every one was taken: {}. The next poll offers the rest again",
            why(stop)
        ),
    }
}

/// The line of `source`, a package not published yet, which waits for its
/// first version until `until`, its cursor as `cursor` says (ADR-0122).
fn unpublished(source: &str, until: Timestamp, cursor: &Remembered) -> Told {
    let tail = match cursor {
        Remembered::Failed(stop) => format!("; the cursor stays where it was: {}", why(stop)),
        Remembered::Advanced | Remembered::Kept | Remembered::Limited(_) => String::new(),
    };
    Told::at(
        standing(cursor),
        format!(
            "{source}: its package is not published yet; it waits for the first version until {until}, as unpublished = \"wait\" asks{tail}"
        ),
    )
}

/// The warning that a listing of `source` stopped at the most pages one
/// poll reads before it reached what the poll before read (ADR-0128).
fn cut_short(source: &str) -> Told {
    Told::warn(format!(
        "{source}: a listing stopped at the most pages one poll reads before it reached what the poll before had read; raise the source's pages, or poll it more often"
    ))
}

/// What `outcome`, a sweep of `source`, says, its events named as `printed`
/// says.
fn swept_as(source: &str, outcome: &Sweep, printed: Printed) -> Vec<Told> {
    let source = source.to_owned();
    match outcome {
        Sweep::Failed { sweep, polls, most } => failed(&source, sweep, (polls, *most), printed),
        Sweep::Unchanged => vec![Told::info(format!(
            "{source}: unchanged since the last poll"
        ))],
        Sweep::Unpublished { until, cursor } => vec![unpublished(&source, *until, cursor)],
        Sweep::Unkept(why) => vec![Told::warn(format!(
            "{source}: the installation token it reads with was minted but not kept, as {why}. This run reads with it; the next mints it again."
        ))],
        Sweep::Refused(maker) => vec![Told::warn(format!(
            "{source}: took no new release of {maker} this pull, as it keeps as many tombstones of its releases as peer_share lets it; the next pull reads them again"
        ))],
        Sweep::Ahead(maker) => vec![Told::warn(format!(
            "{source}: passed over an envelope of {maker} whose proof was made too far ahead of now"
        ))],
        Sweep::Stopped(stop) => vec![Told::at(
            stopping(stop),
            format!(
                "{source}: stopped: {}. The next poll asks again.",
                why(stop)
            ),
        )],
        Sweep::Missing(reason) => vec![Told::info(format!(
            "{source}: {reason}. The next poll reads it again, as missing = \"wait\" says."
        ))],
        Sweep::Listed {
            members,
            joined,
            left,
        } => vec![listed(
            &source,
            *members,
            (joined.as_slice(), left.as_slice()),
        )],
        Sweep::Polled {
            first,
            begun,
            cut,
            found,
            announced,
            cursor,
            remembers,
        } => {
            let head = polled_head(&source, (*first, begun), (*found, announced.len()));
            let mut lines = vec![Told::at(
                standing(cursor),
                format!("{head}{}", polled_tail(cursor)),
            )];
            lines.extend(cut.then(|| cut_short(&source)));
            lines.push(remembering(&source, *remembers));
            lines.extend(freshly((&source, printed), announced));
            lines
        }
        Sweep::Reported {
            window,
            pulls,
            shown,
            announced,
            cursor,
        } => reported(
            (&source, printed),
            (window, *pulls, *shown),
            announced,
            cursor,
        ),
        Sweep::Withdrawn {
            identity,
            announced,
        } => announced
            .iter()
            .map(|announced| {
                withdrew(identity, announced).reworded(|said| format!("{source}: {said}"))
            })
            .collect(),
        Sweep::Released {
            announced,
            withheld,
        } => {
            let mut lines: Vec<Told> = withheld
                .iter()
                .map(|why| {
                    Told::warn(format!(
                        "{source}: a held tag was let go unannounced, as {why}"
                    ))
                })
                .collect();
            lines.extend(freshly((&source, printed), announced));
            lines
        }
    }
}

/// What `sweep`, a failed sweep of `source`, says, with how many of its
/// source's `polls` in a row failed: a warning while fewer than `most`
/// did, and an error once as many did, where how many is not known, or
/// where its forge refused the read as it refuses every later one
/// (ADR-0125).
fn failed(
    source: &str,
    sweep: &Sweep,
    (polls, most): (&Result<u32, String>, u32),
    printed: Printed,
) -> Vec<Told> {
    let mut lines = swept_as(source, sweep, printed);
    let (level, said) = match polls {
        _ if sweep.refused().is_some() => (
            Level::Error,
            "A later poll is refused the same way until the config or its token changes, so the run fails at once.".to_owned(),
        ),
        Ok(polls) if *polls < most => (
            Level::Warn,
            format!("{polls} of its polls in a row failed; the run fails once {most} do."),
        ),
        Ok(polls) => (
            Level::Error,
            format!(
                "{polls} of its polls in a row failed, as many as [run] failing_polls lets, so the run fails."
            ),
        ),
        Err(why) => (
            Level::Error,
            format!(
                "How many of its polls in a row failed is not known, as {why}, so the run fails."
            ),
        ),
    };
    match lines.first_mut() {
        Some(head) => {
            let stop = if head.text.ends_with('.') { "" } else { "." };
            *head = Told::at(level, format!("{}{stop} {said}", head.text));
        }
        None => lines.push(Told::at(level, format!("{source}: {said}"))),
    }
    lines
}

/// What a listing of an owner source found: its `members` polled, and the
/// paths of those that `joined` and `left` (ADR-0029).
fn listed(source: &str, members: usize, (joined, left): (&[String], &[String])) -> Told {
    let named = |what: &str, paths: &[String]| {
        if paths.is_empty() {
            String::new()
        } else {
            format!("; {what}: {}", paths.join(", "))
        }
    };
    Told::info(format!(
        "{source}: {members} members polled{}{}",
        named("joined", joined),
        named("left", left)
    ))
}

/// What became of each of `announced`, events of `source` named as
/// `printed` says: held until its time, or what every route did with it.
fn freshly((source, printed): (&str, Printed), announced: &[Fresh]) -> Vec<Told> {
    let mut lines = Vec::new();
    for fresh in announced {
        let event = fresh.event.named_in(printed);
        if let Some(due) = fresh.held {
            lines.push(Told::info(format!(
                "{source} {event}: held for its Release until {due}"
            )));
        }
        lines.extend(fresh.announced.iter().map(|announced| {
            report(announced).reworded(|said| format!("{source} {event}: {said}"))
        }));
    }
    lines
}

/// What a route did withdrawing the release `identity` (ADR-0048).
#[must_use]
pub fn withdrew(identity: &Identity, announced: &Announced) -> Told {
    let identity = identity.as_str();
    let route = announced.route.as_str();
    match &announced.outcome {
        Outcome::Sent { steps: sent } if sent.is_empty() => Told::info(format!(
            "{route}: withdrew {identity}; nothing was left to delete"
        )),
        Outcome::Sent { steps: sent } => {
            Told::info(format!("{route}: withdrew {identity} ({})", steps(sent)))
        }
        _ => report(announced).reworded(|said| format!("withdrawing {identity}: {said}")),
    }
}

/// What one chore did.
#[must_use]
pub fn chored(kept: &HousekeptSchedule) -> Told {
    let Schedule {
        route,
        thread,
        chore,
        ..
    } = &kept.schedule;
    let route = route.as_str();
    let done = match chore {
        Chore::Archive => "archived",
        Chore::Lock => "locked",
    };
    match &kept.outcome {
        Chored::Done => Told::info(format!("{route}: thread {thread} {done}")),
        Chored::Dropped(reason) => Told::warn(format!(
            "{route}: thread {thread} not {done}, and not tried again: {reason}"
        )),
        Chored::Later(stop) => Told::error(format!(
            "{route}: thread {thread} not {done} yet: {}. The next run tries again.",
            why(stop)
        )),
    }
}

/// Why a run stopped.
#[must_use]
pub fn why(reason: &Stop) -> String {
    match reason {
        Stop::RetryAfter(after) => format!("the destination asked to wait {after:#}"),
        Stop::Refused(reason)
        | Stop::Unreachable(reason)
        | Stop::Unread(reason)
        | Stop::Store(reason)
        | Stop::Template(reason)
        | Stop::Marker(reason)
        | Stop::Offer(reason)
        | Stop::Proof(reason)
        | Stop::Source(reason)
        | Stop::Denied(_, reason)
        | Stop::RateLimited(reason)
        | Stop::Limit(reason) => reason.clone(),
    }
}

fn step(step: &Step) -> String {
    match step {
        Step::Post => "post".to_owned(),
        Step::Crosspost => "crosspost".to_owned(),
        Step::OpenThread => "thread".to_owned(),
        Step::Chunk(index) => format!("chunk {index}"),
        Step::Pin => "pin".to_owned(),
        Step::Unpin => "unpin".to_owned(),
        Step::Deliver(inbox) => format!("delivery to {inbox}"),
        Step::Deliveries => "deliveries to followers".to_owned(),
        Step::Edit { part: 0, .. } => "edit".to_owned(),
        Step::Edit { part, .. } => format!("edit of chunk {part}"),
        Step::Delete(0) => "deletion of the post".to_owned(),
        Step::Delete(index) => format!("deletion of chunk {index}"),
        Step::Rename(_) => "thread renamed".to_owned(),
        Step::Updates(_) => "updates to followers".to_owned(),
        Step::Deletes => "deletions to followers".to_owned(),
    }
}

/// The steps, named and listed.
#[must_use]
pub fn steps(steps: &[Step]) -> String {
    steps.iter().map(step).collect::<Vec<_>>().join(", ")
}

/// What one route did with an announcement.
#[must_use]
pub fn report(announced: &Announced) -> Told {
    let route = announced.route.as_str();
    let level = match &announced.outcome {
        Outcome::Stopped { reason, .. } => stopping(reason),
        Outcome::Sealed { stopped: true } => Level::Error,
        _ => Level::Info,
    };
    Told::at(level, reported_as(route, &announced.outcome))
}

/// What `route` did with an announcement whose outcome is `outcome`.
fn reported_as(route: &str, outcome: &Outcome) -> String {
    match outcome {
        Outcome::Sent { steps: sent } => format!("{route}: announced ({})", steps(sent)),
        Outcome::AlreadyAnnounced => format!("{route}: already announced; nothing sent"),
        Outcome::Sealed { stopped: false } => {
            format!("{route}: its private post is up to date; what it shows is not told")
        }
        Outcome::Sealed { stopped: true } => format!(
            "{route}: stopped before its private post was up to date; why is not told. The next run sends what remains."
        ),
        Outcome::Unedited => format!("{route}: an edit of nothing it announced; nothing sent"),
        Outcome::Skipped(reason) => format!("{route}: skipped, as {reason}; nothing sent"),
        Outcome::Gathered { key, due } => {
            format!("{route}: gathered into the group {key}, announced at {due}; nothing sent yet")
        }
        Outcome::Quieted { told, .. } => {
            format!("{route}: held for quiet hours until {told}; nothing sent yet")
        }
        Outcome::Held { by, until } => {
            format!("{route}: run {by} holds it until {until}; nothing sent by this run")
        }
        Outcome::Stopped {
            landed,
            remaining,
            reason,
        } => {
            format!(
                "{route}: stopped: {}. Landed: {}. The next run sends what remains: {}.",
                why(reason),
                if landed.is_empty() {
                    "nothing".to_owned()
                } else {
                    steps(landed)
                },
                if remaining.is_empty() {
                    "nothing".to_owned()
                } else {
                    steps(remaining)
                },
            )
        }
    }
}

/// What a job did, and why the delivery it came by could not be released
/// where it could not.
#[must_use]
pub fn worked(worked: &Worked) -> Vec<Told> {
    let mut said = lines(&worked.did);
    said.extend(worked.unreleased.iter().map(|unreleased| {
        Told::warn(format!("{unreleased}; its sender's next delivery of it is refused until housekeeping forgets it"))
    }));
    said
}

/// What `did` is logged as, a line each.
fn lines(did: &Did) -> Vec<Told> {
    match did {
        Did::Announced(announced) => announced.iter().map(report).collect(),
        Did::Followed(followed) => vec![follow(followed)],
        Did::Interacted(interacted) => interacted.iter().map(answered).collect(),
        Did::Pressed(pressing) => vec![pressed(pressing)],
        Did::Withheld(withheld) => vec![withheld_line(withheld)],
        Did::Polled(swept) => swept.iter().flat_map(polled).collect(),
        Did::Fanned(each) => each.iter().flat_map(lines).collect(),
        Did::Folded(Ok(moved)) => vec![Told::info(format!(
            "a webhook's change moved {moved} kept pull requests"
        ))],
        Did::Folded(Err(reason)) => vec![Told::error(format!(
            "a webhook's change could not be kept: {reason}"
        ))],
        Did::Stepped(stepped_queues) => stepped_queues.iter().flat_map(stepped).collect(),
    }
}

/// What an owner's webhook announcing nothing is logged as.
fn withheld_line(withheld: &Withheld) -> Told {
    let why = match withheld {
        Withheld::Unlisted => {
            "the owner's last membership record does not name its repository".to_owned()
        }
        Withheld::Left => "its repository left the owner's selection".to_owned(),
        Withheld::Unread(reason) => {
            format!("the owner's membership record could not be read: {reason}")
        }
        Withheld::Unnamed(reason) => format!("its project template names none: {reason}"),
        Withheld::Collides(reason) => reason.clone(),
    };
    Told::warn(format!("a webhook's release was not announced: {why}"))
}

/// What a job left undone as herald stopped is logged as, with why the
/// delivery it came by could not be released where it could not.
#[must_use]
pub fn unworked(job: &Job, released: &Result<(), String>) -> Told {
    let what = match job {
        Job::Announce { event, .. } | Job::App { event, .. } => {
            format!("the announcement of {}", event.identity().as_str())
        }
        Job::Follow { .. } => "an activity".to_owned(),
        Job::Poll { source, .. } => format!("the poll of {}", source.as_str()),
        Job::Interact { destination, .. } => {
            format!("the commands given on {}", destination.as_str())
        }
        Job::Press { pressed, .. } => {
            format!("a press on {}", pressed.destination.as_str())
        }
        Job::Fanned { jobs, .. } => format!("the {} jobs of one delivery", jobs.len()),
        Job::Each(jobs) => format!("the {} jobs of one request", jobs.len()),
        Job::Fold { source, .. } => {
            format!("the change to {}'s kept pull requests", source.as_str())
        }
        Job::Pushed { source, .. } => format!("what a peer pushed into {}", source.as_str()),
        Job::Step { source, .. } => format!("the steps of {}'s merge queues", source.as_str()),
    };
    Told::warn(match released {
        Ok(()) => format!("herald stopped before it worked {what}"),
        Err(unreleased) => format!("herald stopped before it worked {what}; {unreleased}"),
    })
}

/// What a request refused for `reason` is logged as.
#[must_use]
pub fn refused(reason: &str) -> Told {
    Told::warn(format!("a request was refused: {reason}"))
}

/// What a record a listing skipped as corrupt, at `path`, asks of whoever
/// keeps the store.
#[must_use]
pub fn skipped(path: &str) -> Told {
    Told::warn(format!(
        "the record {path} could not be read and was skipped; fix or remove it"
    ))
}

/// What housekeeping did, or why it stopped.
#[must_use]
pub fn kept(kept: &Result<Housekept, Stop>) -> Vec<Told> {
    match kept {
        Ok(housekept) => housekept
            .kept
            .iter()
            .map(chored)
            .chain(housekept.skipped.iter().map(|path| skipped(path)))
            .chain(housekept.released.iter().flat_map(polled))
            .collect(),
        Err(stop) => vec![Told::error(format!(
            "housekeeping stopped: {}. The next round tries again.",
            why(stop)
        ))],
    }
}

fn answered(interacted: &Interacted) -> Told {
    let asked = &interacted.asked;
    let command = asked.command.name();
    let destination = asked.destination.as_str();
    match (&interacted.answer.trouble, &interacted.sent) {
        (Some(trouble), _) => Told::error(format!(
            "{destination}: {command} could not be answered: {trouble}"
        )),
        (None, Err(error)) => Told::error(format!(
            "{destination}: the answer to {command} could not be sent: {error}"
        )),
        (None, Ok(())) => Told::info(format!(
            "{destination}: {command} was answered in {}",
            asked.place.id
        )),
    }
}

fn pressed(pressing: &Pressing) -> Told {
    let pressed = &pressing.pressed;
    let verb = pressed.button.verb.name();
    let destination = pressed.destination.as_str();
    match (&pressing.answer.trouble, &pressing.sent) {
        (Some(trouble), _) => Told::error(format!(
            "{destination}: a press of {verb} could not be answered: {trouble}"
        )),
        (None, Err(error)) => Told::error(format!(
            "{destination}: the answer to a press of {verb} could not be sent: {error}"
        )),
        (None, Ok(())) => Told::info(format!(
            "{destination}: a press of {verb} was answered in {}",
            pressed.place.id
        )),
    }
}

fn follow(followed: &Result<Followed, FollowError>) -> Told {
    let level = match followed {
        Ok(Followed::Ignored(_)) => Level::Warn,
        Err(_) => Level::Error,
        Ok(_) => Level::Info,
    };
    Told::at(level, followed_as(followed))
}

/// What `followed` is logged as.
fn followed_as(followed: &Result<Followed, FollowError>) -> String {
    match followed {
        Ok(Followed::Accepted {
            follower, actor, ..
        }) => format!("{actor}: {follower} follows it now"),
        Ok(Followed::Waiting { follower, actor }) => format!(
            "{actor}: {follower} asks to follow it; approve or reject with `herald followers`"
        ),
        Ok(Followed::Rejected {
            follower, actor, ..
        }) => format!("{actor}: {follower} was turned away"),
        Ok(Followed::Undone { follower, actor }) => {
            format!("{actor}: {follower} no longer follows it")
        }
        Ok(Followed::Ignored(why)) => format!("an activity was ignored: {why}"),
        Err(error) => format!("an activity was not taken, and may be delivered again: {error}"),
    }
}
