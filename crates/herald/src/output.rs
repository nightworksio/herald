//! What the CLI prints: every secret the run may resolve masked on Actions
//! and scrubbed from each line, warnings as workflow annotations, and every
//! line kept to one (ADR-0007, ADR-0002); and what each command did, in
//! words.

use std::collections::BTreeMap;
use std::io::Write;

use herald_compose::{Log, Told};
use herald_config::{Config, LogFormat};
use herald_core::Lines;
use herald_flows::{Gap, ROUND_SECRET};
use herald_ports::{Handed, Scrubs as _};
use herald_store_actions_cache::RUNTIME_TOKEN;
use lunarlight_ci::{Annotation, Level, Variables, inert, inert_json_within, masks};
use lunarlight_json::{Limits, Options};
use lunarlight_redact::Learned;
use lunarlight_secret::Secret;
use lunarlight_shown::Shown;

use super::doctoring::gapped;
use super::lambda::{CREDENTIALS, SECRETS_ARN};
use super::{GITHUB_TOKEN, JOB_TOKEN};

/// Every secret the run may resolve, by its name, but a value that is white
/// space alone.
pub(crate) fn hidden(config: &Config, vars: &BTreeMap<String, String>) -> Vec<Secret<String>> {
    let mut names = config.secrets();
    names.extend([GITHUB_TOKEN, RUNTIME_TOKEN, JOB_TOKEN, ROUND_SECRET]);
    names.extend(CREDENTIALS);
    names
        .iter()
        .filter_map(|name| {
            vars.get(*name)
                .filter(|value| !value.trim().is_empty())
                .map(|value| Secret::named(*name, value.as_str()))
        })
        .collect()
}

/// What a run shows on purpose from its start: the ARN of the Secrets
/// Manager secret [`SECRETS_ARN`] names, where `vars` name one.
pub(crate) fn handed(vars: &BTreeMap<String, String>) -> Handed {
    let handed = Handed::default();
    if let Some(arn) = vars.get(SECRETS_ARN) {
        handed.hand(arn);
    }
    handed
}

/// A writer that writes each line with every secret its scrubber knows
/// shown as `[REDACTED:NAME]`, whatever handed the line to it: an answer a
/// server echoed back, and a token minted as the run went, included
/// (ADR-0007, ADR-0089); and each value [`Handed`] holds left where it
/// stands alone.
pub(crate) struct Scrubbing<'a> {
    inner: &'a mut dyn Write,
    scrubber: Learned,
    handed: Handed,
    line: Vec<u8>,
}

impl<'a> Scrubbing<'a> {
    pub(crate) fn new(inner: &'a mut dyn Write, scrubber: Learned) -> Self {
        Self {
            inner,
            scrubber,
            handed: Handed::default(),
            line: Vec::new(),
        }
    }

    /// The same writer, leaving each value `handed` holds where it stands
    /// alone.
    pub(crate) fn handing(self, handed: Handed) -> Self {
        Self { handed, ..self }
    }

    fn emit(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let scrubbed = self
            .scrubber
            .scrubbed_handing(&String::from_utf8_lossy(bytes), &self.handed.all());
        self.inner.write_all(scrubbed.as_bytes())
    }
}

impl Write for Scrubbing<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.line.extend_from_slice(bytes);
        let held = std::mem::take(&mut self.line);
        for piece in held.split_inclusive(|byte| *byte == b'\n') {
            if piece.ends_with(b"\n") {
                self.emit(piece)?;
            } else {
                self.line = piece.to_vec();
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let line = std::mem::take(&mut self.line);
        if !line.is_empty() {
            self.emit(&line)?;
        }
        self.inner.flush()
    }
}

/// What a run that tells what it did writes to, and the log it writes as
/// (ADR-0089).
pub(crate) struct Logged<'a> {
    out: &'a mut dyn Write,
    log: &'a Log,
}

impl<'a> Logged<'a> {
    pub(crate) fn new(out: &'a mut dyn Write, log: &'a Log) -> Self {
        Self { out, log }
    }

    /// `told`, as the log writes it, after each `debug` line of what was
    /// heard since the last.
    pub(crate) fn told(&mut self, told: &Told) {
        if let Some(crowded) = self.log.crowded() {
            self.told(&crowded);
        }
        if let Some(unkept) = self.log.unkept() {
            self.write(&unkept);
        }
        for unfilled in self.log.filling() {
            self.write(&unfilled);
        }
        for noted in self.log.noted() {
            self.write(&noted);
        }
        self.write(told);
    }

    /// What was heard since the last line, and what the store did, as the
    /// log writes it once a run is done (ADR-0089).
    pub(crate) fn ended(&mut self) {
        let unkept = self.log.unkept();
        for noted in unkept
            .iter()
            .chain(&self.log.filling())
            .chain(&self.log.noted())
            .chain(&self.log.stored())
        {
            self.write(noted);
        }
    }

    fn write(&mut self, told: &Told) {
        if let Some(line) = self.log.written(told) {
            match self.log.format() {
                LogFormat::Text => say(self.out, &line),
                LogFormat::Json => say_json(self.out, &line),
            }
        }
    }

    /// What herald did, as the log writes it.
    pub(crate) fn info(&mut self, text: impl Into<String>) {
        self.told(&Told::info(text));
    }

    /// Each of `told`, as the log writes it.
    pub(crate) fn all(&mut self, told: impl IntoIterator<Item = Told>) {
        for told in told {
            self.told(&told);
        }
    }

    /// What a dry run prints its requests to, as they are.
    pub(crate) fn out(&mut self) -> &mut dyn Write {
        self.out
    }
}

/// The variable GitHub Actions sets to `true` in every job it runs.
const ACTIONS: &str = "GITHUB_ACTIONS";

/// Whether the run is on GitHub Actions.
pub(crate) fn on_actions(vars: &BTreeMap<String, String>) -> bool {
    vars.get_key_value(ACTIONS)
        .into_iter()
        .collect::<Variables>()
        .says(ACTIONS)
}

/// On GitHub Actions, every secret the run may resolve masked before
/// anything else is printed, each of its lines on its own as well, as
/// [`masks`] writes them: each the exact value the runner reads back, kept
/// from [`say`], which would write a control or format character the value
/// holds as its escape and so mask another value (ADR-0007).
pub(crate) fn masked(
    hidden: &[Secret<String>],
    vars: &BTreeMap<String, String>,
    out: &mut dyn Write,
) {
    if !on_actions(vars) {
        return;
    }
    for mask in hidden.iter().flat_map(masks) {
        let _ = writeln!(out, "{}", mask.expose());
    }
}

/// Each gap as a warning, annotated on GitHub Actions and logged
/// elsewhere.
pub(crate) fn warned(gaps: &[Gap], vars: &BTreeMap<String, String>, out: &mut Logged<'_>) {
    for gap in gaps {
        let line = gapped(gap);
        let logged = Told::warn(format!("warning: {line}"));
        warning("herald doctor", (&line, logged), vars, out);
    }
}

/// `line` as a warning annotation titled `title` on GitHub Actions, its
/// message kept to the one line [`say`] writes, and `logged` elsewhere.
pub(crate) fn warning(
    title: &str,
    (line, logged): (&str, Told),
    vars: &BTreeMap<String, String>,
    out: &mut Logged<'_>,
) {
    if on_actions(vars) {
        let shown = Shown(line).to_string();
        let _ = writeln!(
            out.out(),
            "{}",
            Annotation::new(Level::Warning, &shown).title(title)
        );
    } else {
        out.told(&logged);
    }
}

/// Writes `line` as one line, as [`Shown`] writes it, and as no workflow
/// command: every control character, line or paragraph break and Unicode
/// format character it holds from a name or an answer herald was handed is
/// written as its escape, so no line break starts a line a runner could read
/// as a workflow command, no escape makes the terminal do what the forge
/// says, and no bidi override makes a name read as another; a line that
/// starts with `::`, or holds `##[`, `##vso[` or `##teamcity[`, is written
/// as [`inert`] writes it.
pub(crate) fn say(to: &mut dyn Write, line: &str) {
    let _ = writeln!(to, "{}", inert(&Shown(line).to_string()));
}

/// Writes each part of `lines`, a message of herald's own, on a line of
/// its own, as [`say`] writes a line: a line break a part holds from a name
/// or an answer herald was handed is written as its escape, and no part
/// starts a line of another.
pub(crate) fn said(to: &mut dyn Write, lines: &Lines) {
    for part in lines.parts() {
        say(to, part);
    }
}

/// Writes `json`, serialised JSON, as one line, as `inert_json_within`
/// writes it within the length of `json` and at any depth: the white space
/// between its values left out, and every character [`say`] escapes, and
/// each `#` in a string, escaped as JSON escapes it, so no runner reads a
/// workflow command in it and the JSON reads back unchanged.
pub(crate) fn say_json(to: &mut dyn Write, json: &str) {
    let within = Options::new().limits(Limits::new().bytes(json.len()).depth(usize::MAX));
    let _ = writeln!(
        to,
        "{}",
        inert_json_within(json, &within).unwrap_or_default()
    );
}
