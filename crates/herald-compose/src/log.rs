//! What herald's log writes: each line at its level, as words or as a
//! JSON object, every secret herald resolved or sent scrubbed from it, on
//! every host (ADR-0089).

use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};

use herald_config::{Level, LogFormat};
use herald_flows::Missed;
use herald_ports::{Handed, Heard, Scrubs as _};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_redact::Learned;

/// The variable naming the least grave line the log writes, in place of
/// the config's `[log] level`.
pub const LOG_LEVEL: &str = "HERALD_LOG_LEVEL";
/// The variable naming how the log writes each line, in place of the
/// config's `[log] format`.
pub const LOG_FORMAT: &str = "HERALD_LOG_FORMAT";

/// A line of herald's log, at its level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// How grave it is.
    pub level: Level,
    /// What it says.
    pub text: String,
}

impl Told {
    /// What herald saw as it went: no line of it carries what a private
    /// repository holds.
    #[must_use]
    pub fn debug(text: impl Into<String>) -> Self {
        Self::at(Level::Debug, text)
    }

    /// What herald did.
    #[must_use]
    pub fn info(text: impl Into<String>) -> Self {
        Self::at(Level::Info, text)
    }

    /// What herald left undone, passed over or refused.
    #[must_use]
    pub fn warn(text: impl Into<String>) -> Self {
        Self::at(Level::Warn, text)
    }

    /// What stopped or failed.
    #[must_use]
    pub fn error(text: impl Into<String>) -> Self {
        Self::at(Level::Error, text)
    }

    /// `text`, at `level`.
    #[must_use]
    pub fn at(level: Level, text: impl Into<String>) -> Self {
        Self {
            level,
            text: text.into(),
        }
    }

    /// The same line at its level, its words as `reworded` makes them.
    #[must_use]
    pub fn reworded(self, reworded: impl FnOnce(String) -> String) -> Self {
        Self::at(self.level, reworded(self.text))
    }
}

impl PartialEq<&str> for Told {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<String> for Told {
    fn eq(&self, other: &String) -> bool {
        self.text == *other
    }
}

/// How herald's log writes: the least grave line it writes, how it writes
/// each, what scrubs each and what it leaves on purpose, the clock a JSON
/// line takes its time from, what hears what a run does for its `debug`
/// lines, and what hears an activity entry the run could not keep, and the
/// lines it says once as a run starts.
#[derive(Clone)]
pub struct Log {
    level: Level,
    format: LogFormat,
    scrubber: Learned,
    handed: Handed,
    clock: Arc<dyn Clock + Send>,
    heard: Heard,
    missed: Missed,
    starting: Arc<Mutex<Vec<Told>>>,
}

/// The log's clock, as what hears a run times each request by it.
struct Timing(Arc<dyn Clock + Send>);

impl Clock for Timing {
    fn now(&self) -> Timestamp {
        self.0.now()
    }
}

/// What hears a run for a log writing lines from `level` on, timed by
/// `clock`: one that hears nothing where the log writes no `debug` line.
fn hearing(level: Level, clock: &Arc<dyn Clock + Send>) -> Heard {
    if level == Level::Debug {
        Heard::hearing(Timing(Arc::clone(clock)))
    } else {
        Heard::DEAF
    }
}

impl std::fmt::Debug for Log {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Log")
            .field("level", &self.level)
            .field("format", &self.format)
            .field("scrubber", &self.scrubber)
            .field("heard", &self.heard)
            .finish_non_exhaustive()
    }
}

impl Log {
    /// The log `config` sets, [`LOG_LEVEL`] and [`LOG_FORMAT`] as `var`
    /// reads them taking their places, each line scrubbed by `scrubber` and
    /// a JSON line timed by `clock`.
    ///
    /// # Errors
    ///
    /// Where a variable names no level or format, saying which it takes.
    pub fn of<'v>(
        config: &herald_config::Log,
        var: impl Fn(&str) -> Option<Cow<'v, str>>,
        scrubber: Learned,
        clock: impl Clock + Send + 'static,
    ) -> Result<Self, String> {
        let named = |variable: &str, name: &str, takes: String| {
            format!("{variable} is \"{name}\"; {takes}")
        };
        let level = var(LOG_LEVEL)
            .as_deref()
            .map(|name| level(name).map_err(|takes| named(LOG_LEVEL, name, takes)))
            .transpose()?;
        let format = var(LOG_FORMAT)
            .as_deref()
            .map(|name| format(name).map_err(|takes| named(LOG_FORMAT, name, takes)))
            .transpose()?;
        let level = level.unwrap_or(config.level);
        let clock: Arc<dyn Clock + Send> = Arc::new(clock);
        Ok(Self {
            level,
            format: format.unwrap_or(config.format),
            scrubber,
            heard: hearing(level, &clock),
            clock,
            missed: Missed::default(),
            starting: Arc::default(),
            handed: Handed::default(),
        })
    }

    /// The log a host writes before a config is read: the level and
    /// format [`LOG_LEVEL`] and [`LOG_FORMAT`] name, where `var` reads one
    /// each names, and else the defaults, a JSON line timed by `clock`.
    #[must_use]
    pub fn unconfigured<'v>(
        var: impl Fn(&str) -> Option<Cow<'v, str>>,
        clock: impl Clock + Send + 'static,
    ) -> Self {
        let config = herald_config::Log::default();
        let level = var(LOG_LEVEL)
            .as_deref()
            .and_then(Level::named)
            .unwrap_or(config.level);
        let clock: Arc<dyn Clock + Send> = Arc::new(clock);
        Self {
            level,
            format: var(LOG_FORMAT)
                .as_deref()
                .and_then(LogFormat::named)
                .unwrap_or(config.format),
            scrubber: config.scrubber(),
            heard: hearing(level, &clock),
            clock,
            missed: Missed::default(),
            starting: Arc::default(),
            handed: Handed::default(),
        }
    }

    /// The same log, `level` and `format` taking their places where given.
    #[must_use]
    pub fn flagged(self, level: Option<Level>, format: Option<LogFormat>) -> Self {
        let level = level.unwrap_or(self.level);
        Self {
            level,
            format: format.unwrap_or(self.format),
            heard: hearing(level, &self.clock),
            ..self
        }
    }

    /// The same log, what a run does heard by `heard`, which the host
    /// hears its own requests with (ADR-0089).
    #[must_use]
    pub fn hearing(self, heard: Heard) -> Self {
        Self { heard, ..self }
    }

    /// The same log, an activity entry the run could not keep heard by
    /// `missed` (ADR-0099).
    #[must_use]
    pub fn missing(self, missed: Missed) -> Self {
        Self { missed, ..self }
    }

    /// The same log, saying once each of `unfilled`, a value still to fill
    /// that keeps a route, board or destination out of the run (ADR-0006).
    #[must_use]
    pub fn unfilled(self, unfilled: Vec<String>) -> Self {
        self.starting(unfilled.into_iter().map(Told::warn))
    }

    /// The same log, saying once each of `lines` as the run starts.
    #[must_use]
    pub fn starting(self, lines: impl IntoIterator<Item = Told>) -> Self {
        self.starting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(lines);
        self
    }

    /// Each line the run starts with not said yet.
    #[must_use]
    pub fn started(&self) -> Vec<Told> {
        std::mem::take(&mut *self.starting.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What hears an activity entry the run could not keep.
    #[must_use]
    pub const fn missed(&self) -> &Missed {
        &self.missed
    }

    /// The warning that an activity entry could not be kept, once each
    /// time one could not since it was last asked (ADR-0099).
    #[must_use]
    pub fn unkept(&self) -> Option<Told> {
        self.missed.taken().map(|why| crate::told::unkept(&why))
    }

    /// What hears what a run does for its `debug` lines: one that hears
    /// nothing where it writes none.
    #[must_use]
    pub const fn heard(&self) -> &Heard {
        &self.heard
    }

    /// Each `debug` line of what was heard since it was last asked: each
    /// request sent and each route that passed over an event of a public
    /// repository, in the order heard.
    #[must_use]
    pub fn noted(&self) -> Vec<Told> {
        self.heard.noted().iter().map(crate::told::noted).collect()
    }

    /// The `debug` line of what the store read and wrote since it was last
    /// asked, by the kind of record; none where no store was opened.
    #[must_use]
    pub fn stored(&self) -> Option<Told> {
        self.heard
            .stored()
            .map(|stored| crate::told::stored(&stored))
    }

    /// What scrubs each line.
    #[must_use]
    pub const fn scrubber(&self) -> &Learned {
        &self.scrubber
    }

    /// The same log, each value `handed` holds left where it stands alone
    /// in a line.
    #[must_use]
    pub fn handing(self, handed: Handed) -> Self {
        Self { handed, ..self }
    }

    /// How it writes each line.
    #[must_use]
    pub const fn format(&self) -> LogFormat {
        self.format
    }

    /// `told` as the log writes it, scrubbed; nothing where it is less
    /// grave than the least grave line the log writes. A JSON line holds
    /// its `time`, in RFC 3339 and UTC by the log's clock, its `level` and
    /// its `message`.
    #[must_use]
    pub fn written(&self, told: &Told) -> Option<String> {
        (told.level >= self.level).then(|| {
            let text = self
                .scrubber
                .scrubbed_handing(&told.text, &self.handed.all());
            match self.format {
                LogFormat::Text => text,
                LogFormat::Json => {
                    let field = |value: String| serde_json::Value::String(value).to_string();
                    format!(
                        "{{\"time\":{},\"level\":{},\"message\":{}}}",
                        field(self.clock.now().to_string()),
                        field(told.level.name().to_owned()),
                        field(text)
                    )
                }
            }
        })
    }

    /// Each of `told` the log writes, as it writes it: after what was
    /// heard since it was last asked, and before what the store did.
    #[must_use]
    pub fn lines(&self, told: impl IntoIterator<Item = Told>) -> Vec<String> {
        self.crowded()
            .into_iter()
            .chain(self.unkept())
            .chain(self.started())
            .chain(self.noted())
            .chain(told)
            .chain(self.stored())
            .filter_map(|told| self.written(&told))
            .collect()
    }

    /// What the log says once, where its scrubber holds more values than
    /// `[log] scrub_warn_past`: each is still scrubbed.
    #[must_use]
    pub fn crowded(&self) -> Option<Told> {
        self.scrubber.crowded().map(|held| {
            Told::warn(format!(
                "herald holds {held} secret values to scrub, more than [log] scrub_warn_past, {}; each is still scrubbed until it can no longer be valid, and scrub_warn_past may be raised where a run sends this many",
                self.scrubber.many()
            ))
        })
    }
}

/// The level `name` names, or which names one takes.
///
/// # Errors
///
/// Where `name` names no level.
pub fn level(name: &str) -> Result<Level, String> {
    Level::named(name).ok_or_else(|| takes(Level::ALL.map(Level::name)))
}

/// The format `name` names, or which names one takes.
///
/// # Errors
///
/// Where `name` names no format.
pub fn format(name: &str) -> Result<LogFormat, String> {
    LogFormat::named(name).ok_or_else(|| takes(LogFormat::ALL.map(LogFormat::name)))
}

fn takes<const N: usize>(names: [&str; N]) -> String {
    format!("it takes {}", names.join(", "))
}

#[cfg(test)]
mod tests;
