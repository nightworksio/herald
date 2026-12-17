//! `herald status`: what herald did with each event and each press, newest
//! first, and how many inbound requests it refused, read from the activity record
//! the store keeps of each UTC day; a private repository's rows withheld
//! and counted unless the output is said private (ADR-0099, ADR-0069); and
//! each source whose last polls failed (ADR-0125).

use std::collections::BTreeMap;
use std::io::Write;

use herald_compose::{Host, Hosting, ServingOn, Through};
use herald_config::{Config, StatusAccess, Uses};
use herald_core::{
    ActivityDay, Happened, Happening, Lines, OUTCOMES, Printed, RefusedRequests, Routed, Standings,
    UNROUTED, digest, utc_day,
};
use herald_environment::SystemClock;
use herald_flows::{kept_key, replaced_key, signed_link};
use herald_native::random_secret;
use herald_pages::{Link, PAGE};
use herald_ports::{Activity as _, Cursors as _, Keyring, Store};
use jiff::Timestamp;
use lunarlight_ci::{Ci, Inline, Job, STEP_SUMMARY, Summary};
use lunarlight_clock::Clock as _;
use serde::Serialize;

use self::standings::Sources;
use super::cli::Shown;
use super::output::say;
use super::peers::since_when;
use super::stores::composed;
use super::{Connect, DONE, STOPPED, place};

mod standings;

/// The variable naming the file a GitHub Actions job's summary is
/// appended to.
const SUMMARY_FILE: &str = "GITHUB_STEP_SUMMARY";

/// The flags `herald status` takes.
#[derive(Debug, clap::Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch herald status takes is a flag of its own"
)]
pub(crate) struct Flags {
    /// Only what happened since this day, as YYYY-MM-DD, this time, in
    /// RFC 3339, or this long ago, such as "7d".
    #[arg(long)]
    pub(crate) since: Option<String>,
    /// Only what this route did, as `[routes.<id>]` names it.
    #[arg(long)]
    pub(crate) route: Option<String>,
    /// Only the events of this source, as `[sources.<name>]` names it.
    #[arg(long)]
    pub(crate) source: Option<String>,
    /// Only what came to this outcome: sent, already, unedited, skipped,
    /// gathered, held, quieted, sealed, stopped or unrouted for an event; given,
    /// unknown, destination, workspace, post, expired, unpeopled or
    /// unavailable for a press; unverified or replay for a request.
    #[arg(long)]
    pub(crate) outcome: Option<String>,
    /// How it is printed.
    #[arg(long, value_enum, default_value_t = Shown::Text)]
    pub(crate) format: Shown,
    /// Say this output is private, so the entries of private and
    /// internal repositories and every press are printed; without it
    /// they are withheld and counted, unless `[cli] private` says so. A
    /// CI job's log may be public.
    #[arg(long)]
    pub(crate) private: bool,
    /// Append the public entries to the job's summary,
    /// `$GITHUB_STEP_SUMMARY`, as a table, the private ones counted.
    #[arg(long)]
    pub(crate) summary: bool,
    /// Print a link to the status page in place of the entries, lasting 15
    /// minutes and signed under the key herald keeps in its store, made
    /// where it keeps none.
    #[arg(long, conflicts_with_all = UNKEYED)]
    pub(crate) link: bool,
    /// Replace the key the status page's links are signed under, so every
    /// link signed under the key it replaces no longer opens the page.
    #[arg(long, conflicts_with_all = UNKEYED)]
    pub(crate) new_key: bool,
}

/// The flags `--link` and `--new-key` take none of.
const UNKEYED: [&str; 7] = [
    "since", "route", "source", "outcome", "format", "private", "summary",
];

/// What `herald status` is asked.
pub(crate) struct Asked<'a> {
    /// Only what happened since this day, time or length of time ago.
    pub(crate) since: Option<&'a str>,
    /// Only what this route did.
    pub(crate) route: Option<&'a str>,
    /// Only the events of this source.
    pub(crate) source: Option<&'a str>,
    /// Only what came to this outcome.
    pub(crate) outcome: Option<&'a str>,
    /// How it is printed.
    pub(crate) format: Shown,
    /// How private the output is.
    pub(crate) printed: Printed,
    /// Whether the public rows are written to the job's summary as well.
    pub(crate) summary: bool,
}

/// The entries the activity record holds in the window asked for, newest
/// first, narrowed to the routes and outcomes asked for.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Window {
    /// The entries.
    pub(crate) entries: Vec<Happened>,
    /// How many more entries the days it reaches counted but did not keep.
    pub(crate) uncounted: u64,
    /// The requests refused on the days it reaches, by where they were
    /// sent and why.
    pub(crate) refused: Vec<RefusedRequests>,
    /// The sources asked for whose last polls failed.
    pub(crate) sources: Sources,
}

/// What a window prints: its entries the output may show, and how many
/// it withholds as private.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Listed<'w> {
    /// The entries shown.
    pub(crate) entries: Vec<&'w Happened>,
    /// How many were withheld.
    pub(crate) withheld: usize,
    /// How many more its days counted but did not keep.
    pub(crate) uncounted: u64,
    /// The requests refused, which name no repository.
    pub(crate) refused: &'w [RefusedRequests],
    /// The sources asked for whose last polls failed.
    #[serde(flatten)]
    pub(crate) sources: &'w Sources,
}

impl Window {
    /// The entries of `days` that `asked` names since `since`.
    pub(crate) fn of(days: &[ActivityDay], asked: &Asked<'_>, since: Option<Timestamp>) -> Self {
        let days: Vec<&ActivityDay> = days
            .iter()
            .filter(|day| since.is_none_or(|since| day.day >= utc_day(since)))
            .collect();
        let mut entries: Vec<Happened> = days
            .iter()
            .flat_map(|day| &day.entries)
            .filter(|entry| since.is_none_or(|since| entry.at >= since))
            .filter_map(|entry| narrowed(entry, asked))
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.at));
        let mut refused = ActivityDay::default();
        let asks = asked.route.is_none() && asked.source.is_none();
        for refusals in days.iter().flat_map(|day| &day.refused).filter(|refusals| {
            asks && since.is_none_or(|since| refusals.last >= since)
                && asked
                    .outcome
                    .is_none_or(|asked| asked == refusals.why.name())
        }) {
            refused.refusing((&refusals.to, refusals.why), refusals.count, refusals.last);
        }
        Self {
            entries,
            uncounted: days.iter().map(|day| day.more).sum(),
            refused: refused.refused,
            sources: Sources::default(),
        }
    }

    /// It, with the sources whose last polls failed as `sources` says.
    pub(crate) fn with(self, sources: Sources) -> Self {
        Self { sources, ..self }
    }

    /// Whether a route stopped part-way in it, or a source's polls failed
    /// as many times in a row as fail a run or were last refused for good.
    pub(crate) fn stopped(&self) -> bool {
        self.entries.iter().any(Happened::stopped) || self.sources.failing()
    }

    /// What it prints where its output is as private as `printed` says.
    pub(crate) fn listed(&self, printed: Printed) -> Listed<'_> {
        let shows = |entry: &&Happened| entry.public() || printed != Printed::Withheld;
        let entries: Vec<&Happened> = self.entries.iter().filter(shows).collect();
        Listed {
            withheld: self.entries.len() - entries.len(),
            entries,
            uncounted: self.uncounted,
            refused: &self.refused,
            sources: &self.sources,
        }
    }
}

/// The entries `flags` name, as [`status`] prints them: a private
/// repository's printed where `--private` or the config's `[cli] private`
/// says so.
///
/// # Errors
///
/// As [`status`].
pub(crate) async fn flagged(
    config: &Config,
    reach: (&BTreeMap<String, String>, Connect<'_>),
    flags: &Flags,
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    if flags.link || flags.new_key {
        let keyed = Keyed {
            made: random_secret(),
            replace: flags.new_key,
            link: flags.link,
        };
        return linked(config, reach, keyed, out).await;
    }
    let asked = Asked {
        since: flags.since.as_deref(),
        route: flags.route.as_deref(),
        source: flags.source.as_deref(),
        outcome: flags.outcome.as_deref(),
        format: flags.format,
        printed: Printed::of(flags.private, config.cli.private),
        summary: flags.summary,
    };
    status(config, reach, &asked, out).await
}

/// The entries `asked` names, read from the store `vars` names through
/// `connect`, printed to `out` newest first, then each source whose last
/// polls failed: exit 1 where a route stopped in the window, or a source's
/// polls failed as many times in a row as fail a run.
///
/// # Errors
///
/// Its `since` is no day, time or length of time, the record is off, the
/// store keeps none or cannot be read, or the job's summary cannot be
/// written.
pub(crate) async fn status(
    config: &Config,
    (vars, connect): (&BTreeMap<String, String>, Connect<'_>),
    asked: &Asked<'_>,
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    if config.retention.activity.is_none() {
        return Err(OFF.into());
    }
    if asked
        .outcome
        .is_some_and(|outcome| !OUTCOMES.contains(&outcome))
    {
        return Err(format!(
            "--outcome names no outcome; give one of {}",
            OUTCOMES.join(", ")
        )
        .into());
    }
    let since = asked
        .since
        .map(|since| since_when(since, SystemClock.now()))
        .transpose()?;
    let job = Job::of(Ci::GithubActions, &vars.iter().collect());
    let summary = asked
        .summary
        .then(|| {
            job.summary_file()
                .ok_or_else(|| format!("--summary writes to ${SUMMARY_FILE}, which is not set"))
        })
        .transpose()?;
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Keeps,
        place(vars),
    )
    .await?;
    let (days, standings) = composed.run(Days).await?;
    let window = Window::of(&days, asked, since).with(Sources::of(
        standings,
        asked.source,
        config.run.failing_polls.get(),
    ));
    let listed = window.listed(asked.printed);
    match asked.format {
        Shown::Json => say(out, &serde_json::to_string(&listed).unwrap_or_default()),
        Shown::Text => {
            for line in listed.entries.iter().flat_map(|entry| lines(entry)) {
                say(out, &line);
            }
            for refusals in listed.refused {
                say(out, &refusal_line(refusals));
            }
            for line in listed.sources.lines() {
                say(out, &line);
            }
            for line in counted(&listed) {
                say(out, &line);
            }
        }
    }
    if let Some(path) = summary {
        appended(path, &summarised(&window))
            .await
            .map_err(|error| format!("the job's summary could not be written: {error}"))?;
    }
    Ok(if window.stopped() { STOPPED } else { DONE })
}

/// `text` appended to the file at `path`, made where it is missing.
///
/// # Errors
///
/// The file cannot be opened or written.
async fn appended(path: &str, text: &str) -> std::io::Result<()> {
    let mut file = tokio::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .await?;
    tokio::io::AsyncWriteExt::write_all(&mut file, text.as_bytes()).await
}

/// Why `herald status` reads nothing where the record is off.
const OFF: &str = "herald keeps no activity record: [store] activity is false; set it to true, or remove it, to keep one";

/// `entry` as `asked` narrows it: an event of the source asked for, its
/// routes those asked for that came to the outcome asked for; none where
/// nothing of it is asked for.
fn narrowed(entry: &Happened, asked: &Asked<'_>) -> Option<Happened> {
    let outcome = |name: &str| asked.outcome.is_none_or(|asked| asked == name);
    let Happening::Event { source, routes, .. } = &entry.did else {
        let unasked = asked.route.is_none() && asked.source.is_none();
        return (unasked && entry.outcomes().into_iter().any(outcome)).then(|| entry.clone());
    };
    if asked.source.is_some_and(|asked| asked != source) {
        return None;
    }
    let unrouted = routes.is_empty() && asked.route.is_none() && outcome(UNROUTED);
    let taken: Vec<Routed> = routes
        .iter()
        .filter(|routed| asked.route.is_none_or(|asked| asked == routed.route))
        .filter(|routed| outcome(routed.outcome.name()))
        .cloned()
        .collect();
    if !unrouted && taken.is_empty() {
        return None;
    }
    let mut narrowed = entry.clone();
    if let Happening::Event { routes, .. } = &mut narrowed.did {
        *routes = taken;
    }
    Some(narrowed)
}

/// `entry` as lines: one for each route of an event, or one for an event
/// no route took, or a press.
pub(crate) fn lines(entry: &Happened) -> Vec<String> {
    let head = format!("{} {}", entry.at, entry.run.name());
    match &entry.did {
        Happening::Event {
            source,
            identity,
            kind,
            project,
            routes,
            ..
        } => {
            let event = format!("{head} {source} {kind} {identity} of {project}");
            if routes.is_empty() {
                return vec![format!("{event}: {UNROUTED}")];
            }
            routes
                .iter()
                .map(|routed| format!("{event}: {} {}", routed.route, routed.said()))
                .collect()
        }
        Happening::Press {
            destination,
            chat,
            verb,
            pull,
            answer,
            ..
        } => {
            let on = pull.as_ref().map_or_else(String::new, |pull| {
                format!(" of {}/{}#{}", pull.host, pull.repository, pull.number)
            });
            vec![format!(
                "{head} {} pressed on {destination} by {chat}{on}: {}",
                verb.name(),
                answer.name()
            )]
        }
    }
}

/// `refusals` as one line.
pub(crate) fn refusal_line(refusals: &RefusedRequests) -> String {
    format!(
        "{} requests to {} refused: {}, the last at {}",
        refusals.count,
        refusals.to,
        refusals.why.name(),
        refusals.last
    )
}

/// The lines that count what `listed` does not show.
fn counted(listed: &Listed<'_>) -> Vec<String> {
    let withheld = (listed.withheld > 0).then(|| {
        format!(
            "{} private entries were withheld; --private, or [cli] private, prints them.",
            listed.withheld
        )
    });
    let uncounted = (listed.uncounted > 0).then(|| {
        format!(
            "{} more entries were counted on busy days but not kept.",
            listed.uncounted
        )
    });
    withheld.into_iter().chain(uncounted).collect()
}

/// The public entries of `window` as a job's summary, the private ones
/// counted: a summary is shown to whoever reads the job.
pub(crate) fn summarised(window: &Window) -> String {
    let listed = window.listed(Printed::Withheld);
    let rows: Vec<String> = listed
        .entries
        .iter()
        .flat_map(|entry| lines(entry))
        .chain(listed.refused.iter().map(refusal_line))
        .chain(listed.sources.lines())
        .map(|line| format!("| {} |\n", Inline(&line.replace(['\r', '\n'], " "))))
        .collect();
    fitted(&rows, listed.withheld, STEP_SUMMARY)
}

/// A job's summary of `rows` and `withheld` private entries counted, in
/// at most `most` bytes: the rows that do not fit left out, and counted.
fn fitted(rows: &[String], withheld: usize, most: usize) -> String {
    let head = if rows.is_empty() {
        "## herald status\n\nNothing public happened in the window.\n"
    } else {
        "## herald status\n\n| What herald did |\n| --- |\n"
    };
    let withheld = if withheld > 0 {
        format!("\n{withheld} private entries are not shown here.\n")
    } else {
        String::new()
    };
    let mut summary = Summary::new(head, rows)
        .within(most.saturating_sub(withheld.len()))
        .written(|cut| {
            format!(
                "\n{} of {} entries are left out: a job's summary holds at most {most} bytes.\n",
                cut.left, cut.total
            )
        });
    summary.push_str(&withheld);
    summary
}

/// A new token reading the status page's JSON, `token`, printed to `out`
/// once with the hash herald.toml keeps; said on `err` where the system's
/// random generator made none.
pub(crate) fn token(token: Option<String>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let Some(token) = token else {
        say(
            err,
            "the system's random generator failed, so no token was made",
        );
        return STOPPED;
    };
    say(out, &format!("The status page's token: {token}"));
    say(
        out,
        "Give it to the reader of /status.json as its bearer token, and keep its hash in herald.toml under [status]:",
    );
    say(out, &format!("tokens = [\"sha256:{}\"]", digest(&token)));
    say(
        out,
        "It reads the status page's JSON and nothing else. herald prints it only this once, and keeps nothing but its hash.",
    );
    DONE
}

/// What `--link` and `--new-key` ask of the status page's link key: a key
/// made from `made` where one is needed, the kept one replaced where
/// `replace` says, and a link signed under it where `link` says.
struct Keyed {
    /// A new key, where the system's random generator made one.
    made: Option<String>,
    /// Whether the kept key is replaced.
    replace: bool,
    /// Whether a link is printed.
    link: bool,
}

/// What `keyed` asks, done in the store `vars` names through `connect`,
/// and said on `out`.
///
/// # Errors
///
/// A link is asked for where the config serves no page by link or names
/// no public address, the store keeps no records or cannot be read or
/// written, or no key could be made or signed with.
async fn linked(
    config: &Config,
    (vars, connect): (&BTreeMap<String, String>, Connect<'_>),
    keyed: Keyed,
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    let url = if keyed.link {
        if !config.status.serve || config.status.access != StatusAccess::Link {
            return Err(UNLINKED.into());
        }
        Some(config.server.url.as_deref().ok_or(UNADDRESSED)?)
    } else {
        None
    };
    let replace = keyed.replace;
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Keeps,
        place(vars),
    )
    .await?;
    let link = composed.run(keyed).await?;
    if replace {
        say(
            out,
            "The status page's link key is replaced: no link signed under the key it replaces opens the page.",
        );
    }
    if let (Some(url), Some(link)) = (url, link) {
        let printed = format!("{}{PAGE}?{}", url.trim_end_matches('/'), link.query());
        connect.hand(&printed);
        say(out, &printed);
        say(
            out,
            &format!(
                "It opens the status page until {}, to whoever holds it; herald status --new-key ends it sooner.",
                link.until
            ),
        );
    }
    Ok(DONE)
}

/// Why no link is printed where the config serves no page by link.
const UNLINKED: &str = "the status page is not served by link; set [status] serve = true, and access = \"link\" or leave access out";

/// Why no link is printed where the config names no public address.
const UNADDRESSED: &str =
    "a link to the status page starts with [server] url; set it to herald's public address";

impl<H: Host> Through<H> for Keyed {
    type Done = Result<Option<Link>, String>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        let keyless = || {
            format!(
                "the {} store keeps no records, so it holds no key for the status page's links; choose a store that keeps records",
                serving.config.store.kind()
            )
        };
        let keys = serving.ports.store.link_keys().ok_or_else(keyless)?;
        let key = if self.replace {
            replaced_key(keys, self.made).await?
        } else {
            kept_key(keys, self.made).await?
        };
        if !self.link {
            return Ok(None);
        }
        signed_link(serving.ports.signer, &key, serving.ports.clock.now())
            .await
            .map(Some)
    }
}

/// Every day the store's activity record keeps, and how each source stood
/// after its last poll.
struct Days;

impl<H: Host> Through<H> for Days {
    type Done = Result<(Vec<ActivityDay>, Standings), String>;

    async fn through<S: Store, K: Keyring>(
        self,
        serving: &ServingOn<'_, H, S, K>,
        _: &str,
    ) -> Self::Done {
        let unkept = || {
            format!(
                "the {} store keeps no activity record; choose a store that keeps records",
                serving.config.store.kind()
            )
        };
        let said = |error: herald_ports::StoreError| error.to_string();
        let activity = serving.ports.store.activity().ok_or_else(unkept)?;
        let days = activity.activity_days().await.map_err(said)?;
        let standings = serving
            .ports
            .store
            .cursors()
            .standings()
            .await
            .map_err(said)?
            .map(|read| read.value)
            .unwrap_or_default();
        Ok((days, standings))
    }
}

#[cfg(test)]
mod tests;
