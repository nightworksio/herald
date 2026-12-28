//! herald's CLI (ADR-0009): `herald announce --from github`, `--from gitlab`
//! or `--from forgejo` in a forge's CI, `herald poll` and `herald housekeep`
//! on a schedule, `herald server` as a long-running endpoint, and `herald
//! doctor` anywhere.
//!
//! [`run_until`] is the whole CLI, handed its arguments, its environment, the
//! way to reach each base URL and what stops a server, so it runs the same
//! under test as on a runner.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::future::Future;
use std::io::{IsTerminal as _, Read as _, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use clap::Parser as _;
use herald_config::{Config, FILES_ALLOWED, Reach, Unread, Uses, Within, load_with};
use herald_core::{Lines, Printed};
use herald_environment::SystemClock;
use herald_flows::{Announced, Chored, Outcome, Remembered, Stop, Sweep, Swept};
use herald_native::random_secret;
use herald_ports::Handed;
use herald_sources_forge::Forge;
use jiff::{SignedDuration, Timestamp};
use lunarlight_ci::{Ci, Job, Variables};
use lunarlight_clock::Clock as _;
use lunarlight_redact::Learned;
use lunarlight_secret::Secret;
use same_file::Handle;
use send_wrapper::SendWrapper;

mod actions_policy;
mod announce;
mod approve_token;
mod apps;
mod asking;
mod cli;
mod connect;
mod doctoring;
mod dry_run;
mod edited;
mod followers;
mod health;
mod importing;
mod init;
mod keygen;
mod lambda;
mod merging;
mod orphaning;
mod output;
mod pages;
mod peers;
mod permissions;
mod presetting;
mod preview;
mod queue_setup;
mod queueing;
mod release;
mod rerunning;
mod serving;
mod setup;
mod signals;
mod sourcing;
mod status;
mod stores;
mod withdrawing;

pub use connect::{Connect, Connection, Connector, NATIVE, native, waiting};
pub use doctoring::schema as doctor_schema;
pub use signals::stopped;

use announce::{Announce, Routed, announcing, announcing_from};
use cli::{Activitypub, Cli, Command, Reading, RunForge, Running, Tokens};
use doctoring::{DoctorArgs, Doctoring};
use herald_compose::Log;
use herald_compose::told::{chored, polled_as, skipped, why};
use herald_compose::{GITHUB_TOKEN, Hosting, Told};
use output::{Logged, Scrubbing, hidden, masked, said, say, warned, warning};
use preview::previewing;
use serving::serving;
use stores::composed;

/// Every route announced, already announced, or held by another run; every
/// source polled and its cursor moved on; or every chore that fell due done
/// or dropped.
pub const DONE: u8 = 0;
/// A route stopped part-way, a source waits for the next poll, a chore
/// waits for the next run, or the run could not start.
pub(crate) const STOPPED: u8 = 1;
/// The config has mistakes.
pub(crate) const MISTAKEN: u8 = 2;

/// A GitLab CI job's own token.
const JOB_TOKEN: &str = "CI_JOB_TOKEN";
/// Where `herald server` listens, in place of the config's.
const LISTEN: &str = "HERALD_LISTEN";
/// What bounds a request's whole time, in milliseconds, in place of the
/// config's `[http] total`.
const TIMEOUT_MS: &str = "HERALD_TIMEOUT_MS";

/// What a setup command says where it stopped before writing.
const UNWRITTEN: &str = "Nothing was written.";

/// `why` a setup command stopped, and that nothing was written.
fn unwritten(why: Lines) -> Lines {
    why.and(UNWRITTEN)
}

/// `made`, its error worded as herald says it.
fn worded<T>(made: Result<T, impl Display>) -> Result<T, String> {
    made.map_err(|error| error.to_string())
}

/// The CLI, run with `args`, in an environment of `vars`, reaching each base
/// URL through what `connect` makes for it, and writing to `out` and `err`.
/// It answers the process's exit code. A server it runs runs until `stop`
/// completes, and fails where it completes with why.
pub async fn run_until(
    args: &[String],
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stop: impl Future<Output = Result<(), String>>,
) -> u8 {
    Box::pin(stopping(args, vars, connect, out, err, Box::pin(stop))).await
}

/// [`run_until`] with `stop` boxed, so one CLI serves whatever stops it.
async fn stopping(
    args: &[String],
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    stop: Pin<Box<dyn Future<Output = Result<(), String>> + '_>>,
) -> u8 {
    let cli = match parsed(args, out, err) {
        Ok(cli) => cli,
        Err(code) => return code,
    };
    let reading = match cli.command {
        Command::Init(asked) => {
            let init = initialised(&cli.config, &asked, (vars, connect), (out, err));
            return Box::pin(init).await;
        }
        Command::Import(asked) => {
            return imported(&cli.config, &asked, (vars, connect), (out, err)).await;
        }
        Command::Token(Tokens::Marker) => return marker(random_secret(), out, err),
        Command::Token(Tokens::New { app }) => return apps::token(&app, random_secret(), out, err),
        Command::Token(Tokens::Status) => return status::token(random_secret(), out, err),
        Command::Token(Tokens::Store) => return stores::token(random_secret(), out, err),
        Command::Health { url, timeout } => {
            let listen = vars.get(LISTEN).map(String::as_str);
            let configured = || {
                read(&cli.config, vars)
                    .ok()
                    .map(|config| config.server.listen)
            };
            let url = health::url(url, listen, configured);
            return health::health(&url, Duration::from_millis(timeout), out, err).await;
        }
        Command::Activitypub(Activitypub::Keygen { file, bits, force }) => {
            return keygen::keygen(&file, (bits.into(), force), random_secret(), out, err);
        }
        Command::Read(reading) => reading,
    };
    let doctored = match &reading {
        Reading::Doctor(Doctoring { asked, .. }) => Some(*asked),
        _ => None,
    };
    if let Some(asked) = doctored.filter(|asked| asked.permissions) {
        return needed(&cli.config, vars, asked.job, out, err);
    }
    let destined = match &reading {
        Reading::Preview(flags) => flags.destination.as_deref(),
        _ => None,
    };
    let config = match destined {
        Some(kind) => preview::destined(kind, &cli.config, vars).map_err(|message| {
            said(err, &message);
            MISTAKEN
        }),
        None => configured(&cli.config, vars, doctored, out, err),
    };
    let config = match config {
        Ok(config) => config,
        Err(code) => return code,
    };
    let (within, scrubber, hidden, handed) = guarded(&config, vars, connect);
    let json = doctored.is_some_and(|asked| asked.format == doctoring::Format::Json);
    masked(&hidden, vars, if json { &mut *err } else { &mut *out });
    let out = &mut Scrubbing::new(out, scrubber.clone()).handing(handed.clone());
    let err = &mut Scrubbing::new(err, scrubber.clone()).handing(handed.clone());
    let log = match Log::of(
        &config.log,
        |name| var(vars, name).map(Cow::Borrowed),
        scrubber,
        SystemClock,
    ) {
        Ok(log) => log.flagged(cli.log_level, cli.log_format).handing(handed),
        Err(message) => {
            say(err, &message);
            return MISTAKEN;
        }
    };
    let within = within
        .hearing(log.heard().clone())
        .missing(log.missed().clone());
    let connect = &within;
    let answering = answered(reading, &config, &cli.config, vars, connect, out, err);
    let run = match Box::pin(answering).await {
        ControlFlow::Continue(run) => run,
        ControlFlow::Break(code) => return code,
    };
    let log = log.unfilled(config.left_out());
    let done = {
        let out = &mut Logged::new(out, &log);
        out.told(&herald_compose::told::configured(&config));
        if let Some(layer) = doctoring::warning(&run, vars) {
            let gaps = Box::pin(doctoring::gaps(&config, layer, vars)).await;
            warned(&gaps, vars, out);
        }
        let done = Box::pin(ran(run, config, vars, connect, out, stop)).await;
        out.ended();
        done
    };
    let code = ended(done, &mut Logged::new(err, &log));
    let _ = out.flush();
    let _ = err.flush();
    code
}

/// `herald init` as `asked`, writing the config at `path`, answered on
/// standard input.
async fn initialised(
    path: &str,
    asked: &init::Answers,
    (vars, connect): (&BTreeMap<String, String>, Connect<'_>),
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    let answers = &mut tokio::io::BufReader::new(tokio::io::stdin());
    let trying = init::Trying {
        vars,
        connect,
        unechoed: std::io::stdin()
            .is_terminal()
            .then_some(&rpassword::read_password),
    };
    let done = init::initialising(path, asked, (answers, out), (random_secret, &trying));
    finished(Box::pin(done).await, err)
}

/// `herald import` as `asked`, into the config at `path`, answered on
/// standard input.
async fn imported(
    path: &str,
    asked: &importing::Importing,
    (vars, connect): (&BTreeMap<String, String>, Connect<'_>),
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> u8 {
    let answers = &mut tokio::io::BufReader::new(tokio::io::stdin());
    finished(
        importing::importing(path, asked, (vars, connect), answers, out).await,
        err,
    )
}

/// `connect` within `config`'s outbound bounds, and the scrubber it and
/// every output of the run share, which knows each secret of `config` that
/// `vars` set, given too (ADR-0089); with what the run shows on purpose,
/// as [`output::handed`] starts it, which they share as well.
fn guarded<'c>(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'c>,
) -> (Connector<'c>, Learned, Vec<Secret<String>>, Handed) {
    let within = connect.within(
        config
            .http
            .clone()
            .timed(vars.get(TIMEOUT_MS).map(String::as_str)),
    );
    let hidden = hidden(config, vars);
    let scrubber = config.log.scrubber().timed(SystemClock);
    for secret in &hidden {
        scrubber.keep(secret);
    }
    let handed = output::handed(vars);
    let within = within.scrubbing(scrubber.clone()).handing(handed.clone());
    (within, scrubber, hidden, handed)
}

/// The CLI `args` ask for, or the code it ends with once its help, version
/// or mistake is printed.
fn parsed(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> Result<Cli, u8> {
    Cli::try_parse_from(args).map_err(|error| {
        let rendered = error.render();
        let _ = if error.use_stderr() {
            write!(err, "{rendered}")
        } else {
            write!(out, "{rendered}")
        };
        u8::try_from(error.exit_code()).unwrap_or(MISTAKEN)
    })
}

/// The config at `path`, or the code a run ends with where it cannot be
/// read: the doctor's findings where `doctored` asks for them, or else why.
fn configured(
    path: &str,
    vars: &BTreeMap<String, String>,
    doctored: Option<DoctorArgs>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Config, u8> {
    read(path, vars).map_err(|message| {
        let reach = doctored.and_then(|_| reach(path, vars));
        if let Some(code) =
            doctored.and_then(|asked| doctoring::unread(asked, &message, reach.clone(), out))
        {
            return code;
        }
        said(err, &message);
        if let Some(reach) = reach {
            say(err, &reach);
        }
        MISTAKEN
    })
}

/// The command that runs against the config, run until it is done or
/// `stop` completes.
async fn ran(
    run: Running,
    config: Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut Logged<'_>,
    stop: Pin<Box<dyn Future<Output = Result<(), String>> + '_>>,
) -> Result<u8, Lines> {
    match run {
        Running::Announce {
            from,
            release,
            event,
            app,
            dry_run,
            private,
        } => {
            let printed = Printed::of(private, config.cli.private);
            if let (Some(event), Some(app)) = (&event, &app) {
                let written = apps::Written {
                    app,
                    event,
                    dry_run,
                    printed,
                };
                apps::announcing_event(&config, vars, connect, written, out).await
            } else {
                let announcing = Announce {
                    forge: from.map_or(Forge::GitHub, RunForge::forge),
                    release: release.as_deref(),
                    dry_run,
                    printed,
                };
                announcing_from(&config, vars, connect, announcing, out).await
            }
        }
        Running::Poll { private } => {
            let printed = Printed::of(private, config.cli.private);
            polling(&config, vars, connect, printed, out).await
        }
        Running::Merge => merging::round(&config, vars, connect, out).await,
        Running::Housekeep => housekeeping(&config, vars, connect, out).await,
        Running::Server { listen } => {
            Box::pin(serving(
                &config,
                vars,
                connect,
                listen.as_deref(),
                out,
                stop,
            ))
            .await
        }
        Running::Lambda => Box::pin(lambda::lambda(config, vars, connect, out)).await,
        Running::Followers(asked) => {
            followers::following(&config, vars, connect, &asked, out.out()).await
        }
        Running::ApproveToken(asked) => {
            let input = &mut std::io::stdin().lock();
            approve_token::tokening(&config, vars, connect, (&asked, input), out.out()).await
        }
        Running::Withdraw {
            names,
            every_route,
            dry_run,
        } => {
            let asked = withdrawing::Asked::of(&names, every_route, dry_run)?;
            withdrawing::withdrawing(&config, vars, connect, asked, out).await
        }
    }
}

/// The code a setup command ends with, saying why where it stopped.
fn finished(done: Result<u8, Lines>, err: &mut dyn Write) -> u8 {
    done.unwrap_or_else(|message| {
        said(err, &message);
        STOPPED
    })
}

/// The code a run that tells what it did ends with, logging why where it
/// stopped.
fn ended(done: Result<u8, Lines>, err: &mut Logged<'_>) -> u8 {
    done.unwrap_or_else(|message| {
        err.all(message.into_parts().into_iter().map(Told::error));
        STOPPED
    })
}

/// The variable `name`, where `vars` set it and it is not empty.
fn var<'v>(vars: &'v BTreeMap<String, String>, name: &str) -> Option<&'v str> {
    vars.get(name)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
}

/// Answers a command that reads the config at `path` and finishes, breaking
/// with its exit code, or continues with the command that runs against it.
async fn answered(
    reading: Reading,
    config: &Config,
    path: &str,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ControlFlow<u8, Running> {
    ControlFlow::Break(match reading {
        Reading::Doctor(asked) => {
            Box::pin(doctoring::doctoring(
                config,
                path,
                &asked,
                vars,
                connect,
                (out, err),
            ))
            .await
        }
        Reading::Store => {
            say(out, config.clone().on(Hosting::Actions.name()).store.kind());
            DONE
        }
        Reading::Orphans(cli::Orphaning::Clear {
            report,
            route,
            seen,
            ..
        }) => {
            let asked = (report.as_str(), route.as_deref(), seen.as_deref());
            let done = orphaning::cleared(config, vars, connect, asked, out);
            finished(done.await, err)
        }
        Reading::Rerun {
            rule,
            apply,
            job,
            private,
            ..
        } => {
            let printed = Printed::of(private, config.cli.private);
            let asked = ((rule.as_deref(), printed), apply, job.as_slice());
            let done = rerunning::rerunning(config, vars, connect, asked, out);
            finished(done.await, err)
        }
        Reading::MergeQueue {
            queue,
            apply,
            private,
        } => {
            let printed = Printed::of(private, config.cli.private);
            let asked = ((queue.as_deref(), printed), apply);
            let done = merging::merging(config, vars, connect, asked, out);
            finished(Box::pin(done).await, err)
        }
        Reading::Queue {
            view,
            format,
            private,
        } => {
            let asked = (
                view.as_deref(),
                format,
                Printed::of(private, config.cli.private),
            );
            let done = queueing::queueing(config, vars, connect, asked, out);
            finished(done.await, err)
        }
        Reading::Preview(flags) => {
            let input = &mut std::io::stdin().lock();
            previewing(config, &flags, (input, connect), (out, err)).await
        }
        Reading::Set(setting) => {
            let done = setup::set_up(config, vars, connect, &setting, &random_secret, out).await;
            finished(done, err)
        }
        Reading::Setup(cli::SettingUp::MergeQueue(asked)) => {
            let answers = &mut tokio::io::BufReader::new(tokio::io::stdin());
            let done =
                queue_setup::setting_up(config, path, (vars, connect), &asked, answers, out).await;
            finished(done, err)
        }
        Reading::Preset(asked) => {
            let answers = &mut tokio::io::BufReader::new(tokio::io::stdin());
            finished(
                presetting::presetting(path, vars, &asked, answers, out).await,
                err,
            )
        }
        Reading::Status(flags) => finished(
            status::flagged(config, (vars, connect), &flags, out).await,
            err,
        ),
        Reading::Peer(asked) => {
            let answers = &mut tokio::io::BufReader::new(tokio::io::stdin());
            let done = peers::peering(config, path, &asked, (vars, connect), answers, out).await;
            finished(done, err)
        }
        Reading::Run(run) => return ControlFlow::Continue(run),
    })
}

/// [`run_until`], with a server it runs running until the process ends.
pub async fn run(
    args: &[String],
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    Box::pin(run_until(
        args,
        vars,
        connect,
        out,
        err,
        std::future::pending(),
    ))
    .await
}

/// `done`, its error worded after `what`, as herald says a file could not
/// be read or written.
fn filed<T>(done: std::io::Result<T>, what: &str) -> Result<T, String> {
    done.map_err(|error| format!("{what}: {error}"))
}

/// The text of the file at `path`.
fn text(path: &str) -> Result<String, String> {
    filed(
        std::fs::read_to_string(path),
        &format!("{path} could not be read"),
    )
}

/// `text` written to a new file at `path`, never over one that exists.
fn created(path: &str, text: &str) -> Result<(), String> {
    filed(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .and_then(|mut file| file.write_all(text.as_bytes())),
        &format!("{path} could not be written"),
    )
}

/// `text` written to the file at `path`.
fn rewrite(path: &str, text: String) -> Result<(), String> {
    filed(
        std::fs::write(path, text),
        &format!("{path} could not be written"),
    )
}

/// `herald doctor --permissions` on the config at `path`, read on a host
/// whose environment is `vars`, for the job's own token of the CI `job`
/// where it names one; a config holding a mistake is refused as every
/// command refuses it.
fn needed(
    path: &str,
    vars: &BTreeMap<String, String>,
    job: Option<doctoring::TokenOf>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let read = text(path)
        .map_err(Lines::from)
        .and_then(|text| Ok((needs(path, &text, vars)?, loaded(path, &text, vars)?)));
    match read {
        Ok((needs, config)) => {
            match job {
                Some(doctoring::TokenOf::Actions) => {
                    permissions::print_job(&herald_config::granted(&config, &needs), out);
                }
                None => permissions::print(&needs, out),
            }
            DONE
        }
        Err(message) => {
            said(err, &message);
            MISTAKEN
        }
    }
}

/// What each destination and source of the config `text`, read from
/// `path` on a host whose environment is `vars`, needs at its platform.
fn needs(
    path: &str,
    text: &str,
    vars: &BTreeMap<String, String>,
) -> Result<Vec<herald_config::Needs>, Lines> {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    let beside = Beside::new(directory, vars)?;
    let tables = herald_config::tables(path, text, &beside)?;
    Ok(herald_config::needs(&tables, &herald_compose::kinds()))
}

fn read(path: &str, vars: &BTreeMap<String, String>) -> Result<Config, Lines> {
    loaded(path, &text(path)?, vars)
}

/// The config `text` writes, as read from the file at `path` on a host
/// whose environment is `vars`.
fn loaded(path: &str, text: &str, vars: &BTreeMap<String, String>) -> Result<Config, Lines> {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    let beside = Beside::new(directory, vars)?;
    let mut config = load_with(path, text, &beside, &herald_compose::kinds())?;
    beside_config(&mut config, directory);
    for layered in config.layers.each.values_mut() {
        beside_config(layered, directory);
    }
    Ok(config)
}

/// `config` with its SQLite store's file, where it keeps one, read beside
/// the config in `directory`.
fn beside_config(config: &mut Config, directory: &Path) {
    if let Some(options) = config.store.of::<herald_store_sqlite::StoreOptions>() {
        let mut options = options.clone();
        options.path = Some(options.file(directory).display().to_string());
        config.store = herald_config::ConfiguredStore::new(options);
    }
}

/// The files a config in `directory` names, each read from beside it or
/// from a directory `[files] allowed` names within `reach`, and the
/// variables it reads from `vars`.
struct Beside<'a> {
    directory: &'a Path,
    own: Option<PathBuf>,
    reach: Reach,
    vars: &'a BTreeMap<String, String>,
}

impl<'a> Beside<'a> {
    /// The files a config in `directory` names, on a host whose environment
    /// is `vars`.
    ///
    /// # Errors
    ///
    /// Where [`FILES_ALLOWED`] lists a directory that is not absolute or
    /// not one on this host, naming none of it.
    fn new(directory: &'a Path, vars: &'a BTreeMap<String, String>) -> Result<Self, String> {
        let own = canonical(dotted(directory));
        let reach = match var(vars, FILES_ALLOWED) {
            Some(listed) => Reach::Listed(
                std::env::split_paths(listed)
                    .map(|listed| {
                        listed
                            .is_absolute()
                            .then(|| canonical(&listed))
                            .flatten()
                            .map(|resolved| resolved.display().to_string())
                            .ok_or_else(|| format!("{FILES_ALLOWED} lists a directory that is not absolute or not a directory on this host; list each directory from the root, joined as PATH joins its own"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            None => own.as_ref().map_or(Reach::Named, |own| {
                Reach::Beside(own.display().to_string())
            }),
        };
        Ok(Self {
            directory,
            own,
            reach,
            vars,
        })
    }

    /// The config's directory, `.` where its path names none.
    fn directory(&self) -> &Path {
        dotted(self.directory)
    }
}

/// `directory`, `.` where it names none.
fn dotted(directory: &Path) -> &Path {
    if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    }
}

/// What this host lets the config at `path` name in `[files] allowed`, and
/// where it took that from, where `vars` name it rightly.
fn reach(path: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    Beside::new(directory, vars)
        .ok()
        .map(|beside| beside.reach.said())
}

/// The directory at `path`, every link followed, where it is one.
fn canonical(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path)
        .ok()
        .filter(|resolved| resolved.is_dir())
}

/// The text of the file at `resolved`, every link followed, read through
/// the handle it was opened as, where that handle is still the file at
/// `resolved` and `resolved` still holds no link once it is open; none
/// where it is not.
fn opened(resolved: &Path) -> std::io::Result<Option<String>> {
    let handle = Handle::from_file(std::fs::File::open(resolved)?)?;
    unmoved(&handle, resolved)
        .then(|| {
            let mut text = String::new();
            handle.as_file().read_to_string(&mut text).map(|_| text)
        })
        .transpose()
}

/// Whether `handle` is the file at `resolved`, which holds no link.
fn unmoved(handle: &Handle, resolved: &Path) -> bool {
    std::fs::canonicalize(resolved).is_ok_and(|again| again == resolved)
        && Handle::from_path(resolved).is_ok_and(|now| now == *handle)
}

impl herald_config::Files for Beside<'_> {
    fn read(&self, file: &str, within: Within<'_>) -> Result<String, Unread> {
        let failed = |error: std::io::Error| Unread::Failed(error.to_string());
        let resolved = std::fs::canonicalize(self.directory().join(file)).map_err(failed)?;
        let inside = match within {
            Within::Beside => self
                .own
                .as_ref()
                .is_some_and(|own| resolved.starts_with(own)),
            Within::Allowed(directory) => {
                resolved.starts_with(directory) && self.reach.holds(&resolved.display().to_string())
            }
        };
        if !inside {
            return Err(Unread::Outside);
        }
        if !resolved.is_file() {
            return Err(Unread::Failed("it is no file".to_owned()));
        }
        opened(&resolved).map_err(failed)?.ok_or(Unread::Outside)
    }

    fn read_inside(&self, file: &str) -> Result<String, String> {
        self.read(file, Within::Beside)
            .map_err(|unread| match unread {
                Unread::Outside => format!(
                    "its links lead outside {}, the config's directory",
                    self.directory().display()
                ),
                Unread::Failed(why) => why,
            })
    }

    fn reach(&self) -> Reach {
        self.reach.clone()
    }

    fn resolved(&self, directory: &str) -> Option<String> {
        canonical(Path::new(directory)).map(|resolved| resolved.display().to_string())
    }

    fn variable(&self, name: &str) -> Option<String> {
        var(self.vars, name).map(str::to_owned)
    }
}

/// The secret `herald token marker` names for the marker key it prints.
const MARKER_SECRET: &str = "HERALD_MARKER_SECRET";

/// A new marker secret printed once, or why none could be made.
fn marker(secret: Option<String>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let Some(secret) = secret else {
        say(
            err,
            "the system's random generator failed, so no secret was made",
        );
        return STOPPED;
    };
    say(out, &format!("{MARKER_SECRET}={secret}"));
    say(
        out,
        &format!(
            "Store it as the secret {MARKER_SECRET}, and name it in herald.toml as [markers] key = {{ secret = \"{MARKER_SECRET}\" }}. herald prints it only this once."
        ),
    );
    DONE
}

/// Where this run takes its leases: the CI run and job it is in, or
/// `local`; each job then names its leases with a nonce no other takes, so
/// two jobs of one CI run never share them.
fn place(vars: &BTreeMap<String, String>) -> String {
    let variables: Variables<'_> = vars.iter().collect();
    let github = Job::of(Ci::GithubActions, &variables);
    let gitlab = Job::of(Ci::GitlabCi, &variables);
    if let Some((id, attempt)) = github.run_id().zip(github.run_attempt()) {
        format!("github/{id}/{attempt}")
    } else if let Some((pipeline, job)) = gitlab.run_id().zip(gitlab.job_id()) {
        format!("gitlab/{pipeline}/{job}")
    } else {
        "local".to_owned()
    }
}

async fn polling(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    printed: Printed,
    out: &mut Logged<'_>,
) -> Result<u8, Lines> {
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Polls,
        place(vars),
    )
    .await?;
    let began = SystemClock.now();
    let swept = {
        let live = SendWrapper::new(RefCell::new(&mut *out));
        composed
            .poll_heard(&|swept: &Swept| live.borrow_mut().all(polled_as(swept, printed)))
            .await
    };
    if swept.is_empty() {
        out.info("The config names no source to poll.");
    }
    let run = (config.run.deadline, config.server.work.spare);
    if let Some(line) = deadline_told(&swept, (began, SystemClock.now()), run) {
        warning("herald poll", (&line, Told::warn(line.clone())), vars, out);
    }
    Ok(stopped_by(&swept).max(pages::logged(&composed, out).await))
}

/// The code a round of `swept` ends a run with, each told as a poll tells
/// it, its events named as `printed` says.
fn swept_as(swept: &[Swept], printed: Printed, out: &mut Logged<'_>) -> u8 {
    for swept in swept {
        out.all(polled_as(swept, printed));
    }
    stopped_by(swept)
}

/// The code a round of `swept` ends a run with: stopped where one of them
/// did.
fn stopped_by(swept: &[Swept]) -> u8 {
    if swept.iter().any(|swept| halted(&swept.outcome)) {
        STOPPED
    } else {
        DONE
    }
}

/// Whether a stop failed: one at the run's limit hands what is left to the
/// next run (ADR-0133).
const fn failed(stop: &Stop) -> bool {
    !matches!(stop, Stop::Limit(_))
}

/// Whether `outcome` stops the run: a failed sweep, once as many polls of
/// its source in a row failed as `[run] failing_polls` lets (ADR-0125); the
/// cursor of what it polled or reported kept, as a route stopped; or a route
/// it announced, released or withdrew through that stopped, for any reason
/// but the run's limit (ADR-0133).
fn halted(outcome: &Sweep) -> bool {
    let routed = |announced: &[Announced]| {
        announced.iter().any(|announced| {
            matches!(&announced.outcome, Outcome::Stopped { reason, .. } if failed(reason))
        })
    };
    if outcome.failed() {
        return outcome.fails_the_run();
    }
    match outcome {
        Sweep::Polled {
            cursor: Remembered::Limited(_),
            announced,
            ..
        } => announced.iter().any(|fresh| routed(&fresh.announced)),
        Sweep::Polled {
            cursor: Remembered::Kept,
            ..
        }
        | Sweep::Reported {
            cursor: Remembered::Kept,
            ..
        }
        | Sweep::Unpublished {
            cursor: Remembered::Kept,
            ..
        } => true,
        Sweep::Released { announced, .. } => announced.iter().any(|fresh| routed(&fresh.announced)),
        Sweep::Withdrawn { announced, .. } => routed(announced),
        _ => false,
    }
}

/// The line saying a poll that `began` stopped at its `deadline`, where one
/// of `swept` met the run's limit once no more than `spare` was left of it
/// at `now` (ADR-0133).
fn deadline_told(
    swept: &[Swept],
    (began, now): (Timestamp, Timestamp),
    (deadline, spare): (SignedDuration, SignedDuration),
) -> Option<String> {
    let reached = now
        .duration_since(began)
        .checked_add(spare)
        .is_none_or(|spent| spent >= deadline);
    (reached && swept.iter().any(|swept| limited(&swept.outcome))).then(|| {
        format!(
            "The poll stopped at its deadline, {deadline:#} after it began; the rest waits for the next poll."
        )
    })
}

/// Whether `outcome` met the run's limit, which leaves the rest to the
/// next poll (ADR-0133).
const fn limited(outcome: &Sweep) -> bool {
    matches!(
        outcome,
        Sweep::Stopped(Stop::Limit(_))
            | Sweep::Polled {
                cursor: Remembered::Limited(_),
                ..
            }
    )
}

async fn housekeeping(
    config: &Config,
    vars: &BTreeMap<String, String>,
    connect: Connect<'_>,
    out: &mut Logged<'_>,
) -> Result<u8, Lines> {
    let composed = composed(
        config,
        vars,
        connect,
        Hosting::Actions,
        Uses::Announces,
        place(vars),
    )
    .await?;
    let kept = composed.housekeep().await.map_err(|stop| why(&stop))?;
    if kept.kept.is_empty() {
        out.info("No chore is due.");
    }
    let mut code = DONE;
    for chore in &kept.kept {
        if matches!(chore.outcome, Chored::Later(_)) {
            code = STOPPED;
        }
        out.told(&chored(chore));
    }
    for path in &kept.skipped {
        out.told(&skipped(path));
    }
    Ok(code)
}

#[cfg(test)]
mod tests;
