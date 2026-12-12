//! Reading `herald.toml`: the loader each section is read with, and the
//! sections read in turn into a config.

use std::ops::Range;

use herald_core::KindSpecs;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use herald_kinds::Fault;

use crate::config::Config;
use crate::error::{ConfigError, Errors};
use crate::example::explained;
use crate::files::{Files, contained};
use crate::kinds::{At, Kinds};
use herald_core::position;
use herald_core::quoted_list as list;
use secrets::{Secrets, secret_keys};

pub(crate) type Value<'i> = Spanned<DeValue<'i>>;

fn contains(span: &Range<usize>, at: &Range<usize>) -> bool {
    span.start <= at.start && at.end <= span.end
}

fn path_at(base: &str, value: &Value<'_>, at: &Range<usize>) -> String {
    match value.get_ref() {
        DeValue::Table(table) => table
            .iter()
            .find(|(key, child)| contains(&key.span(), at) || contains(&child.span(), at))
            .map_or_else(
                || base.to_owned(),
                |(key, child)| path_at(&format!("{base}.{}", key.get_ref()), child, at),
            ),
        DeValue::Array(items) => items
            .iter()
            .enumerate()
            .find(|(_, item)| contains(&item.span(), at))
            .map_or_else(
                || base.to_owned(),
                |(index, item)| path_at(&format!("{base}[{index}]"), item, at),
            ),
        _ => base.to_owned(),
    }
}

pub(crate) struct Loader<'t> {
    file: &'t str,
    text: &'t str,
    kinds: &'t Kinds,
    specs: KindSpecs,
    errors: Vec<ConfigError>,
    regions: Vec<presets::Region>,
    numbers: std::collections::BTreeMap<usize, usize>,
    stood: std::collections::BTreeMap<usize, String>,
    store_at: String,
    reads: Vec<variables::Read>,
    store_span: Range<usize>,
}

impl<'t> Loader<'t> {
    /// A loader of the file `file` holding `text`, reading kinds by
    /// `kinds`, with nothing found yet.
    fn new(file: &'t str, text: &'t str, kinds: &'t Kinds) -> Self {
        Self {
            file,
            text,
            kinds,
            specs: KindSpecs::default(),
            errors: Vec::new(),
            regions: Vec::new(),
            numbers: std::collections::BTreeMap::new(),
            stood: std::collections::BTreeMap::new(),
            store_at: crate::layers::STORE.to_owned(),
            reads: Vec::new(),
            store_span: 0..0,
        }
    }
}

impl<'t> Loader<'t> {
    /// A loader of the file `file` holding `text`, reading kinds by
    /// `kinds`, the values `reads` from the host's environment, and the
    /// store of the host `host` where it reads its own; with each value
    /// still to fill `root`, the file's table, writes.
    fn reading(
        (file, text, kinds): (&'t str, &'t str, &'t Kinds),
        root: &DeTable<'_>,
        (reads, host): (&[variables::Read], Option<&str>),
    ) -> (Self, Vec<(usize, crate::Unfilled)>) {
        let mut loader = Self::new(file, text, kinds);
        loader.reads = reads.to_vec();
        if let Some(host) = host {
            loader.store_at = crate::layers::stored_at(host);
        }
        let found = unfilled::scanned(root, reads);
        loader.numbers = unfilled::numbered(&found);
        (loader, found)
    }
}

impl Loader<'_> {
    fn error(&mut self, span: &Range<usize>, path: &str, message: impl Into<String>) {
        let Some(message) = self.read_at(span, message.into()) else {
            return;
        };
        let (at, message) = match self.regions.iter().find(|region| region.holds(span.start)) {
            Some(region) => region.told(span.start, message),
            None => (span.start, message),
        };
        let (line, column) = position(self.text, at);
        self.errors.push(ConfigError {
            line,
            column,
            path: path.to_owned(),
            message,
        });
    }

    /// `fault`, reported where the table at `at` writes it.
    pub(crate) fn fault(&mut self, at: At<'_>, fault: &Fault) {
        let path = match &fault.key {
            Some(key) => format!("{}.{key}", at.path),
            None => at.path.to_owned(),
        };
        self.error(at.span, &path, fault.message.clone());
    }

    pub(crate) fn typed<T: DeserializeOwned + JsonSchema>(
        &mut self,
        value: Value<'_>,
        path: &str,
    ) -> Option<T> {
        let mut typed = None;
        let explain = |message: &str, at: &str| {
            let within: Vec<&str> = at
                .strip_prefix(path)
                .unwrap_or_default()
                .split('.')
                .filter(|step| !step.is_empty())
                .map(|step| step.split_once('[').map_or(step, |(key, _)| key))
                .collect();
            explained::<T>(message, &within)
        };
        let clean = self.retrying(value, path, &explain, &mut |value| {
            T::deserialize(ValueDeserializer::from(value)).map(|read| typed = Some(read))
        });
        typed.filter(|_| clean)
    }

    fn retrying(
        &mut self,
        value: Value<'_>,
        path: &str,
        explain: &dyn Fn(&str, &str) -> String,
        attempt: &mut dyn FnMut(Value<'_>) -> Result<(), toml::de::Error>,
    ) -> bool {
        let mut value = value;
        let mut reported = false;
        loop {
            let span = value.span();
            let copy = value.clone();
            let Err(error) = attempt(value) else {
                return !reported;
            };
            let at = error.span().unwrap_or(span.clone());
            let at_path = path_at(path, &copy, &at);
            let message = explain(error.message(), &at_path);
            let DeValue::Table(mut table) = copy.clone().into_inner() else {
                self.error(&at, &at_path, message);
                return false;
            };
            let culprit = table
                .iter()
                .find(|(key, child)| contains(&key.span(), &at) || contains(&child.span(), &at))
                .map(|(key, _)| key.get_ref().to_string());
            let Some(key) = culprit else {
                if !reported {
                    self.error(&at, path, explain(error.message(), path));
                }
                return false;
            };
            self.error(&at, &at_path, message);
            table.remove(key.as_str());
            reported = true;
            value = Spanned::new(span, DeValue::Table(table));
        }
    }

    fn table<'i>(&mut self, value: Value<'i>, path: &str) -> Option<(Range<usize>, DeTable<'i>)> {
        let span = value.span();
        if let DeValue::Table(table) = value.into_inner() {
            return Some((span, table));
        }
        self.error(&span, path, format!("{path} is a table; write [{path}]"));
        None
    }

    /// The table `value` at `path`, parted into the keys `keys` names and
    /// the rest, with where the table is written.
    fn parted<'i>(
        &mut self,
        value: Value<'i>,
        path: &str,
        keys: &[&str],
    ) -> Option<(Value<'i>, Range<usize>, DeTable<'i>)> {
        let (span, table) = self.table(value, path)?;
        let (named, rest): (DeTable<'i>, DeTable<'i>) = table
            .into_iter()
            .partition(|(key, _)| keys.contains(&key.get_ref().as_ref()));
        Some((
            Spanned::new(span.clone(), DeValue::Table(named)),
            span,
            rest,
        ))
    }

    fn kinded<'i>(
        &mut self,
        value: Value<'i>,
        path: &str,
        kinds: &[&str],
    ) -> Option<(String, Value<'i>)> {
        self.kinded_table(value, path, kinds)
            .map(|(kind, span, table)| (kind, Spanned::new(span, DeValue::Table(table))))
    }

    /// The kind `value`'s table names, one of `kinds`, and the rest of the
    /// table with where it is written.
    fn kinded_table<'i>(
        &mut self,
        value: Value<'i>,
        path: &str,
        kinds: &[&str],
    ) -> Option<(String, Range<usize>, DeTable<'i>)> {
        let (span, mut table) = self.table(value, path)?;
        let Some(kind) = table.remove("kind") else {
            self.error(
                &span,
                path,
                format!("give its kind: kind = one of {}", list(kinds)),
            );
            return None;
        };
        let kind_span = kind.span();
        let kind_path = format!("{path}.kind");
        match kind.into_inner() {
            DeValue::String(name) if kinds.contains(&name.as_ref()) => {
                Some((name.into_owned(), span, table))
            }
            DeValue::String(name) => {
                self.error(
                    &kind_span,
                    &kind_path,
                    format!("there is no kind \"{name}\"; the kinds are {}", list(kinds)),
                );
                None
            }
            _ => {
                self.error(
                    &kind_span,
                    &kind_path,
                    format!("a kind is a string, one of {}", list(kinds)),
                );
                None
            }
        }
    }

    fn named<'i>(&mut self, value: Option<Value<'i>>, path: &str) -> Vec<(String, Value<'i>)> {
        let Some(value) = value else {
            return Vec::new();
        };
        let Some((_, table)) = self.table(value, path) else {
            return Vec::new();
        };
        table
            .into_iter()
            .map(|(name, value)| (name.into_inner().into_owned(), value))
            .collect()
    }

    /// Each table of the section `section`, as where it is written, its
    /// name and its keys, and then each of `expanded`.
    fn sectioned<'i>(
        &mut self,
        value: Option<Value<'i>>,
        section: &str,
        expanded: Vec<presets::Part<'i>>,
    ) -> Vec<presets::Part<'i>> {
        self.named(value, section)
            .into_iter()
            .map(|(name, value)| (format!("{section}.{name}"), name, value))
            .chain(expanded)
            .collect()
    }

    /// Each of `syntax`, the mistakes the file's TOML makes.
    fn syntax(&mut self, syntax: &[toml::de::Error]) {
        for error in syntax {
            self.error(&error.span().unwrap_or(0..0), "", error.message());
        }
    }

    /// Every mistake found, in the order the file writes them.
    fn failed(self) -> Errors {
        let mut errors = self.errors;
        errors.sort_by_key(|error| (error.line, error.column));
        Errors {
            file: self.file.to_owned(),
            errors,
        }
    }
}

/// The config `text` holds, read from the file named `file`, with each
/// template file, member file and shared block list read through `read`;
/// a local preset is not read (ADR-0092 decision 4).
///
/// # Errors
///
/// Every mistake in the file, each with its line, column, key and fix.
pub fn load(
    file: &str,
    text: &str,
    read: &dyn Fn(&str) -> Result<String, String>,
    kinds: &Kinds,
) -> Result<Config, Errors> {
    load_with(file, text, &read, kinds)
}

/// The config `text` holds, read from the file named `file`, with each
/// template file, member file and shared block list, and each local
/// preset, read through `files`.
///
/// # Errors
///
/// Every mistake in the file, each with its line, column, key and fix.
pub fn load_with(
    file: &str,
    text: &str,
    files: &dyn Files,
    kinds: &Kinds,
) -> Result<Config, Errors> {
    let (root, syntax) = DeTable::parse_recoverable(text);
    let root = root.into_inner();
    let mut layering = Loader::new(file, text, kinds);
    let secrets = secret_keys(&root);
    let (mut root, reads) = layering.environment(root, (files, &secrets));
    let stores = layering.layered(root.remove(crate::layers::LAYERS));
    let mut errors = layering.errors;
    let mut read = |root: DeTable<'_>, host: Option<&str>| {
        let written = (file, text, reads.as_slice(), &secrets);
        loaded(written, (root, &syntax), files, kinds, host).map_err(|failed| {
            for error in failed.errors {
                if !errors.contains(&error) {
                    errors.push(error);
                }
            }
        })
    };
    let base = read(root.clone(), None);
    let mut each = std::collections::BTreeMap::new();
    for (host, store) in stores {
        let mut layered = root.clone();
        layered.insert(
            Spanned::new(store.span(), crate::layers::STORE.into()),
            store,
        );
        if let Ok(config) = read(layered, Some(&host)) {
            each.insert(host, config);
        }
    }
    match base {
        Ok(mut config) if errors.is_empty() => {
            config.layers.each = each;
            Ok(config)
        }
        _ => {
            errors.sort_by_key(|error| (error.line, error.column));
            Err(Errors {
                file: file.to_owned(),
                errors,
            })
        }
    }
}

/// The config `root`, the file `file` holding `text` with its syntax's
/// mistakes `syntax` and the values `reads` it reads from the host's
/// environment, holds, read through `files` by `kinds`, as the host `host`
/// reads it where its store is the host's own.
fn loaded(
    (file, text, reads, secrets): (&str, &str, &[variables::Read], &Secrets),
    (root, syntax): (DeTable<'_>, &[toml::de::Error]),
    files: &dyn Files,
    kinds: &Kinds,
    host: Option<&str>,
) -> Result<Config, Errors> {
    let (mut loader, found) = Loader::reading((file, text, kinds), &root, (reads, host));
    let mut adopting = Vec::new();
    let (sections, expanded) = loader.expanding((root, syntax), files, &mut adopting);
    let reached = std::cell::Cell::new(false);
    let read = &contained(files, file, loader.allowed(sections.files, files), &reached);
    loader.version(sections.version);
    loader.specs = loader.declared(sections.kinds);
    let (store, kept) = loader.store(sections.store).unzip();
    let (retention, attempts) = kept.unwrap_or_default();
    let marker_key = loader.marker_key(sections.markers);
    let (federation, inherited) = loader.federation(sections.federation, store.as_ref());
    let peers = loader.peers(sections.peers, &federation.revoked);
    let (mut destinations, quiets) = loader.destinations(sections.destinations, &inherited, read);
    loader.feeds(store.as_ref(), &federation, &mut destinations);
    loader.pushes((store.as_ref(), &federation), &peers, &mut destinations);
    let (mut sources, source_spans) = loader.sources(sections.sources, read);
    loader.joined((&mut sources, &source_spans), &peers, &federation.revoked);
    let listed = loader.apps(sections.apps, &sources, store.as_ref());
    let makers = loader.credentials(&listed, (&peers, &federation), (&sources, &source_spans));
    loader.remembering((store.as_ref(), makers), (&mut sources, &source_spans));
    let templates = loader.templates(sections.templates, expanded.templates, read);
    let (models, teams) = (loader.models(sections.models), loader.teams(sections.teams));
    let tasks = loader.tasks(sections.tasks, &models);
    let people = loader.people(sections.people, &destinations);
    let views = loader.views(sections.views, expanded.views, &sources, &tasks);
    let mut queues = loader.merge_queues(sections.merge_queues, expanded.merge_queues, &sources);
    let boards = loader.boards(sections.boards, (expanded.reports, expanded.routes));
    let named = listed.keys().map(String::as_str).collect();
    let mut reports = loader.reports(sections.reports, boards.reports, &views, (&sources, &named));
    let rules = loader.sectioned(sections.rules, "rules", expanded.rules);
    let rules = loader.rules(rules, &views, (&sources, &named), &reports);
    let github_apps = loader.apps_of(
        sections.github_apps,
        store.as_ref(),
        (&sources, &source_spans),
        (&queues.named, &queues.spans),
    );
    let routes = loader.every_route(
        sections.routes,
        (&destinations, &quiets),
        &sources,
        (route::Others::of(&listed, &reports, &rules), boards.routes),
        &templates,
    );
    loader.kept(store.as_ref(), &destinations, (&routes, &templates));
    let render = loader.render(sections.render);
    let compiled = loader.compiled(&templates, &routes, render);
    let server = loader.server_section(sections.server, store.as_ref());
    let mut apps = loader.app_routes(listed, &routes, (&server, &federation, &peers));
    let http = loader.http_section(sections.http, &destinations, read);
    let (schedule, log) = (loader.schedule(sections.schedule), loader.log(sections.log));
    let (announce, run) = loader.announcing((sections.announce, sections.run), server.work.spare);
    let (doctor, cli) = (loader.doctor(sections.doctor), loader.cli(sections.cli));
    let status = loader.status(sections.status, (&apps, &sources), &server, store.as_ref());
    loader.guarded((&sources, &source_spans), &destinations, &routes, doctor);
    let (true, Some(store), Some(templates)) = (loader.errors.is_empty(), store, compiled) else {
        return Err(loader.failed());
    };
    let (off, routes) = off::kept_off(routes, boards.off, queues.off);
    off::taken_out(&off, &mut queues.named, &mut reports, &mut apps);
    let config = Config {
        store,
        retention,
        attempts,
        render,
        marker_key,
        destinations: destinations::unspanned(destinations),
        sources,
        routes,
        off,
        unfilled: loader.unfilled(found),
        variables: variables::variables(reads),
        layers: crate::Layers::read_on(host),
        templates,
        apps,
        github_apps,
        views,
        merge_queues: queues.named,
        reports,
        rules,
        models,
        tasks,
        teams,
        people,
        schedule,
        server,
        federation,
        peers,
        http,
        announce,
        run,
        doctor,
        cli,
        status,
        log,
        kinds: std::mem::take(&mut loader.specs),
        secret_keys: secrets.clone(),
        names_files: reached.get(),
    };
    written::apart(config, loader, (&source_spans, &queues.spans))
}

mod apps;
mod boards;
mod declared;
mod destinations;
mod federation;
mod feeds;
mod github_apps;
mod group;
mod layers;
mod merging;
mod models;
mod off;
mod oidc;
mod pages;
mod peers;
mod people;
mod presets;

pub use presets::{Tables, expansion, tables};
mod pushes;
mod quiet;
mod route;
mod secrets;
mod sections;
mod settings;
mod sources;
mod status;
mod store;
mod templates;
mod unfilled;
mod variables;
mod views;
mod written;
