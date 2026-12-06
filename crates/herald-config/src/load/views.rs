//! `[views.*]`, `[reports.*]` (ADR-0055) and `[rules.*]` (ADR-0056): views
//! read before the reports and rules naming them, and those before the
//! routes naming them among their sources.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::ops::Range;

use herald_core::report::{DAY, SHORTEST};
use herald_core::{
    ADVISORY_REPOSITORIES, Advising, AdvisoriesFrom, Alerting, BLOCKER_LABELS, Blocker, Bots,
    BumpPattern, CAPACITY_REPOSITORIES, Capacity, Combine, Deciding, Duration, Glob, GroupBy,
    LEAST_TEAM, LONGEST_LOAD_WINDOW, Load, MOST_ADVISORIES, MOST_ADVISORIES_ALLOWED,
    MOST_ADVISORY_REPOSITORIES, MOST_BLOCKER_LABELS, MOST_CAPACITY_REPOSITORIES, MOST_LATE_DAYS,
    MOST_LEAST_TEAM, MOST_NUDGES, MOST_RUNS, MOST_RUNS_ALLOWED, MOST_STAGES, MOST_TEAMS, Release,
    ReleasePull, ReportSchedule, Rows, Rules, SHORTEST_LOAD_WINDOW, Slot, SourceName, Stages, Team,
    Teams, Triage, Unshown, View, Withheld, zone,
};
use herald_kinds::{Most, Source};
use jiff::SignedDuration;
use jiff::civil::Time;
use toml::Spanned;

use super::boards::Boarded;
use super::presets::Part;
use super::{Loader, Value, list};
use crate::models::Task;
use crate::views::{
    AdvisoriesFromFile, BUILT_IN_VIEW, BlockerFile, BotsFile, CapacityFrom, CombineFile,
    DecidingFile, DecidingName, DequeuedFile, GroupByFile, OverviewName, RULE_KEYS,
    ReleasePullFile, ReleaseTool, Report, ReportFile, RerunMode, RowsFile, Rule, RuleFile,
    RulesFile, TeamFile, ViewConfig, ViewFile, ViewMode, WithheldFile,
};

/// Why a rule may not re-run a check itself (ADR-0065).
const APPLIED: &str = "a rule only plans a re-run, so mode is \"plan\"; a re-run is made by an operator signed in through the forge, never by a rule on its own";

/// Why a rule that neither nudges nor plans is refused.
const RUNS: &str = "a plan reads from 1 to 100 failed runs on a head, such as runs = 5";
const CAPACITY_MOST: &str =
    "a capacity overview reads from 1 to 100 repositories, such as capacity_repositories = 20";
const CAPACITY_UNSHOWN: &str = "capacity_from and capacity_repositories take effect with overviews = [\"capacity\"], which this view does not name";
const ADVISORY_MOST: &str = "an advisories overview reads from 1 to 100 repositories one by one, such as advisory_repositories = 20";
const ADVISORIES_MOST: &str =
    "an advisories overview reads from 1 to 10000 open advisories, such as most_advisories = 1000";
const ADVISORIES_UNSHOWN: &str = "advisories_from, advisory_repositories and most_advisories take effect with overviews = [\"advisories\"], which this view does not name";
const UNHEADED: &str = "a release's header names the open milestones its milestone selector matches, so header = true needs one, such as release = { milestone = \"v2.0\", header = true }";
const UNLISTED: &str = "a release's issue rows are the open issues of the open milestones its milestone selector matches, so rows = \"issues\" needs one, such as release = { milestone = \"v2.0\", rows = \"issues\" }";
const UNPICKED: &str = "a release picks its pull requests by milestone, label, branch or pull, at least one, such as release = { milestone = \"v2.0\" }";
const IDLE: &str = "a rule nudges at its stages, plans re-runs of flaky checks with flaky = { rerun = true }, alerts on pull requests leaving the merge queue with dequeued = true, alerts on its view's release with release = { ready = true, late = 7 }, or any of them; this one does none";
const UNRELEASED: &str = "a rule's release alerts judge the release of the view it watches, so that view needs one, such as release = { milestone = \"v2.0\" } in its [views.<name>]";
const UNDATED: &str = "release.late reads the due days of the milestones the release's selector matches, so the view's release needs header = true or rows = \"issues\"";

/// Why a view selecting by its authors' association reads none of a source.
const UNASSOCIATED: &str =
    "read a forge that names no author's association, which GitHub alone names";

/// The names of `sources` that list their repositories' open pull requests.
fn queued(sources: &BTreeMap<SourceName, Source>) -> Vec<SourceName> {
    sources
        .iter()
        .filter(|(_, source)| source.queue_cost(Most::default()).is_some())
        .map(|(name, _)| name.clone())
        .collect()
}

impl BotsFile {
    const fn bots(self) -> Bots {
        match self {
            Self::Include => Bots::Include,
            Self::Exclude => Bots::Exclude,
            Self::Only => Bots::Only,
            Self::Batch => Bots::Batch,
        }
    }
}

impl GroupByFile {
    const fn group_by(self) -> GroupBy {
        match self {
            Self::Turn => GroupBy::Turn,
            Self::Repository => GroupBy::Repository,
            Self::Author => GroupBy::Author,
            Self::Area => GroupBy::Area,
            Self::Nothing => GroupBy::Nothing,
        }
    }
}

impl DecidingFile {
    fn deciding(self) -> Deciding {
        match self {
            Self::Named(DecidingName::Herald) => Deciding::Herald,
            Self::Named(DecidingName::Forge) => Deciding::Forge,
            Self::Labels(labels) => Deciding::Labels(
                labels
                    .labels
                    .into_iter()
                    .map(|labelled| (labelled.label, labelled.state))
                    .collect(),
            ),
        }
    }
}

impl RulesFile {
    fn rules(self) -> Rules {
        let shipped = Rules::default();
        Rules {
            draft: self.draft.unwrap_or(shipped.draft),
            queued: self.queued.unwrap_or(shipped.queued),
            conflict: self.conflict.unwrap_or(shipped.conflict),
            changes: self.changes.unwrap_or(shipped.changes),
            failed: self.failed.unwrap_or(shipped.failed),
            pending: self.pending.unwrap_or(shipped.pending),
            approval: self.approval.unwrap_or(shipped.approval),
        }
    }
}

impl BlockerFile {
    const fn blocker(self) -> Blocker {
        match self {
            Self::Label => Blocker::Label,
            Self::Failed => Blocker::Failed,
            Self::Draft => Blocker::Draft,
            Self::Changes => Blocker::Changes,
            Self::Base => Blocker::Base,
        }
    }
}

impl Loader<'_> {
    /// The glob `text` at `path`, where it is one.
    fn glob(&mut self, text: Option<&String>, (path, span): (&str, &Range<usize>)) -> Option<Glob> {
        match Glob::new(text?) {
            Ok(glob) => Some(glob),
            Err(error) => {
                self.error(span, path, error.to_string());
                None
            }
        }
    }

    /// The release the view `file` at `path` shows, where it shows one
    /// (ADR-0081).
    fn release(&mut self, file: &ViewFile, (path, span): (&str, &Range<usize>)) -> Option<Release> {
        let written = file.release.as_ref()?;
        let path = format!("{path}.release");
        let at = |key: &str| format!("{path}.{key}");
        let pull = match &written.pull {
            Some(ReleasePullFile::Tool(ReleaseTool::ReleasePlease)) => {
                Some(ReleasePull::ReleasePlease)
            }
            Some(ReleasePullFile::Tool(ReleaseTool::Changesets)) => Some(ReleasePull::Changesets),
            Some(ReleasePullFile::Head(head)) => self
                .glob(Some(&head.head), (&at("pull.head"), span))
                .map(ReleasePull::Head),
            Some(ReleasePullFile::Title(title)) => self
                .glob(Some(&title.title), (&at("pull.title"), span))
                .map(ReleasePull::Title),
            None => None,
        };
        let picked = written.milestone.is_some()
            || written.label.is_some()
            || written.branch.is_some()
            || written.pull.is_some();
        if !picked {
            self.error(span, &path, UNPICKED.to_owned());
        }
        let shipped: Vec<String> = BLOCKER_LABELS
            .iter()
            .map(|&label| label.to_owned())
            .collect();
        let labels = written.blocker_labels.as_ref().unwrap_or(&shipped);
        if labels.len() > MOST_BLOCKER_LABELS {
            self.error(
                span,
                &at("blocker_labels"),
                format!("a release names at most {MOST_BLOCKER_LABELS} blocker labels"),
            );
        }
        if written.header == Some(true) && written.milestone.is_none() {
            self.error(span, &at("header"), UNHEADED.to_owned());
        }
        if written.rows == Some(RowsFile::Issues) && written.milestone.is_none() {
            self.error(span, &at("rows"), UNLISTED.to_owned());
        }
        let blocked_by = written.blocked_by.as_ref().map_or_else(
            || Blocker::ALL.to_vec(),
            |named| named.iter().map(|blocker| blocker.blocker()).collect(),
        );
        Some(Release {
            milestone: self.glob(written.milestone.as_ref(), (&at("milestone"), span)),
            label: self.glob(written.label.as_ref(), (&at("label"), span)),
            branch: self.glob(written.branch.as_ref(), (&at("branch"), span)),
            pull,
            combine: match written.combine {
                Some(CombineFile::Any) => Combine::Any,
                Some(CombineFile::All) | None => Combine::All,
            },
            blocker_labels: self.globs(labels, (&at("blocker_labels"), span)),
            blocked_by,
            withheld: match written.withheld {
                Some(WithheldFile::Shown) => Withheld::Shown,
                Some(WithheldFile::Masked) => Withheld::Masked,
                Some(WithheldFile::Unknown) | None => Withheld::Unknown,
            },
            header: written.header.unwrap_or(true),
            rows: match written.rows {
                Some(RowsFile::Issues) => Rows::Issues,
                Some(RowsFile::Pulls) | None => Rows::Pulls,
            },
            repository: written.repository.clone(),
        })
    }

    /// Each of `texts`, the globs `path` lists, where every one is one.
    fn globs(&mut self, texts: &[String], (path, span): (&str, &Range<usize>)) -> Vec<Glob> {
        let mut globs = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            match Glob::new(text) {
                Ok(glob) => globs.push(glob),
                Err(error) => self.error(span, &format!("{path}[{index}]"), error.to_string()),
            }
        }
        globs
    }

    /// The sources a view at `path` reads: those it names, each one of
    /// `sources` that lists its repository's open pull requests, or every
    /// such source where it names none.
    fn view_sources(
        &mut self,
        given: Option<Vec<Spanned<String>>>,
        path: &str,
        sources: &BTreeMap<SourceName, Source>,
    ) -> Vec<SourceName> {
        let queued = queued(sources);
        let Some(given) = given else {
            return queued;
        };
        let mut read = Vec::new();
        for source in given {
            let name = SourceName::new(source.get_ref());
            if queued.contains(&name) {
                read.push(name);
                continue;
            }
            let names: Vec<&str> = queued.iter().map(SourceName::as_str).collect();
            let why = if sources.contains_key(&name) {
                "names no repository or owner on a forge, so it lists no pull requests a view reads"
            } else {
                "is no source"
            };
            self.error(
                &source.span(),
                &format!("{path}.sources"),
                format!(
                    "\"{}\" {why}; the sources a view reads are {}",
                    name.as_str(),
                    list(&names)
                ),
            );
        }
        read
    }

    /// Refuses each of `areas`, the area globs the view at `path` narrows
    /// by, that matches no area one of `read`, the sources it reads, names
    /// (ADR-0071); none where one reads areas from CODEOWNERS, whose names
    /// are known only as each file is read (ADR-0073).
    fn known_areas(
        &mut self,
        areas: &[Glob],
        (path, span): (&str, &Range<usize>),
        (read, sources): (&[SourceName], &BTreeMap<SourceName, Source>),
    ) {
        if read
            .iter()
            .filter_map(|name| sources.get(name))
            .any(|source| source.codeowned())
        {
            return;
        }
        let named: BTreeSet<String> = read
            .iter()
            .filter_map(|name| sources.get(name))
            .flat_map(|source| source.area_names())
            .collect();
        let listed: Vec<&str> = named.iter().map(String::as_str).collect();
        let known = if listed.is_empty() {
            "they name none; give a source an areas table".to_owned()
        } else {
            format!("the areas are {}", list(&listed))
        };
        for (index, glob) in areas.iter().enumerate() {
            if !named.iter().any(|name| glob.matches(name)) {
                self.error(
                    span,
                    &format!("{path}.areas[{index}]"),
                    format!(
                        "\"{}\" matches no area the view's sources name; {known}",
                        glob.as_str()
                    ),
                );
            }
        }
    }

    /// Refuses the view `view` at `path` selecting by its authors'
    /// association where one of `read`, the sources it reads, is on a
    /// forge that names none.
    fn associated(
        &mut self,
        view: &View,
        (path, span): (&str, &Range<usize>),
        (read, sources): (&[SourceName], &BTreeMap<SourceName, Source>),
    ) {
        let key = match (
            view.associations.is_empty(),
            view.not.associations.is_empty(),
        ) {
            (false, _) => "author_association",
            (true, false) => "not.author_association",
            (true, true) => return,
        };
        let unnamed: Vec<&str> = read
            .iter()
            .filter(|name| {
                sources
                    .get(*name)
                    .is_some_and(|source| !source.associated())
            })
            .map(SourceName::as_str)
            .collect();
        if !unnamed.is_empty() {
            self.error(
                span,
                &format!("{path}.{key}"),
                format!(
                    "the sources {} {UNASSOCIATED}; read GitHub's sources alone, or remove {key}",
                    list(&unnamed)
                ),
            );
        }
    }

    /// The task of `tasks` deciding each slot `decide` names, at `path`,
    /// where it offers options the slot may settle on.
    fn deciding(
        &mut self,
        decide: BTreeMap<Slot, Spanned<String>>,
        path: &str,
        tasks: &BTreeMap<String, Task>,
    ) -> BTreeMap<Slot, String> {
        let mut deciding = BTreeMap::new();
        for (slot, task) in decide {
            let key = format!("{path}.decide.{}", slot.name());
            match tasks.get(task.get_ref()) {
                None => {
                    let names: Vec<&str> = tasks.keys().map(String::as_str).collect();
                    self.error(
                        &task.span(),
                        &key,
                        format!(
                            "no task is named \"{}\"; the tasks are {}",
                            task.get_ref(),
                            list(&names)
                        ),
                    );
                }
                Some(asked) if !slot.takes(&asked.options) => self.error(
                    &task.span(),
                    &key,
                    format!(
                        "the task \"{}\" decides whose turn it is, so each of its options is a state but unknown, such as waiting-on-review",
                        task.get_ref()
                    ),
                ),
                Some(_) => {
                    deciding.insert(slot, task.into_inner());
                }
            }
        }
        deciding
    }

    /// The view `file` writes at `path`, its table at `span`.
    fn view(
        &mut self,
        file: ViewFile,
        (path, span): (&str, &Range<usize>),
        (sources, tasks): (&BTreeMap<SourceName, Source>, &BTreeMap<String, Task>),
    ) -> ViewConfig {
        let capacity = self.capacity(&file, (path, span));
        let advisories = self.advising(&file, (path, span));
        let load = self.load(&file, (path, span));
        let release = self.release(&file, (path, span));
        let shipped = View::default();
        let mut bumps = Vec::new();
        for (index, text) in file.bumps.iter().enumerate() {
            match BumpPattern::new(text) {
                Ok(pattern) => bumps.push(pattern),
                Err(error) => {
                    self.error(span, &format!("{path}.bumps[{index}]"), error.to_string());
                }
            }
        }
        let view = View {
            states: file.states,
            bots: file.bots.map_or(shipped.bots, BotsFile::bots),
            repositories: self.globs(&file.repositories, (&format!("{path}.repositories"), span)),
            authors: self.globs(&file.authors, (&format!("{path}.authors"), span)),
            associations: file.author_association,
            not: Unshown {
                authors: self.globs(&file.not.authors, (&format!("{path}.not.authors"), span)),
                associations: file.not.author_association,
            },
            labels: self.globs(&file.labels, (&format!("{path}.labels"), span)),
            areas: self.globs(&file.areas, (&format!("{path}.areas"), span)),
            stale: file.stale.map_or(shipped.stale, |stale| stale.0),
            stale_only: file.stale_only,
            group_by: file
                .group_by
                .map_or(shipped.group_by, GroupByFile::group_by),
            deciding: file
                .deciding
                .map_or(shipped.deciding, DecidingFile::deciding),
            rules: file.rules.rules(),
            bumps,
            triage: Triage {
                broken_at: file
                    .broken_at
                    .map_or(shipped.triage.broken_at, NonZeroUsize::get),
                flaky_window: file
                    .flaky
                    .as_ref()
                    .and_then(|flaky| flaky.window)
                    .map_or(shipped.triage.flaky_window, |window| window.0),
                flaky_least: file
                    .flaky
                    .as_ref()
                    .and_then(|flaky| flaky.least)
                    .map_or(shipped.triage.flaky_least, NonZeroUsize::get),
            },
            release,
        };
        let held = view
            .release
            .as_ref()
            .and_then(|release| release.repository.as_ref());
        if let Some(held) = held.filter(|held| !view.holds(held)) {
            self.error(
                span,
                &format!("{path}.release.repository"),
                format!("{held} is not a repository the view holds; name one its repositories match, or remove repository"),
            );
        }
        let shipped = Most::default();
        let read = self.view_sources(file.sources, path, sources);
        self.known_areas(&view.areas, (path, span), (&read, sources));
        self.associated(&view, (path, span), (&read, sources));
        ViewConfig {
            view,
            decide: self.deciding(file.decide, path, tasks),
            sources: read,
            most: Most {
                open: file
                    .most_open
                    .map_or(shipped.open, std::num::NonZeroUsize::get),
                pulls: file.most_pulls.unwrap_or(shipped.pulls),
            },
            mode: file.mode.unwrap_or_default(),
            reconcile: file.reconcile.map(|every| every.0),
            stated: file.listed_visibility,
            conflicts: file.conflicts,
            queue: file.queue,
            capacity,
            advisories,
            load,
        }
    }

    /// How the view `file` at `path` counts its load, where it shows one
    /// (ADR-0075).
    fn load(&mut self, file: &ViewFile, (path, span): (&str, &Range<usize>)) -> Option<Load> {
        let written = file.load.as_ref()?;
        let shipped = Load::default();
        let window = written.window.map_or(shipped.window, |window| window.0);
        if !(SHORTEST_LOAD_WINDOW..=LONGEST_LOAD_WINDOW).contains(&window) {
            let (shortest, longest) = (
                Duration(SHORTEST_LOAD_WINDOW).written(),
                Duration(LONGEST_LOAD_WINDOW).written(),
            );
            self.error(
                span,
                &format!("{path}.load.window"),
                format!("a load counts reviews given over a window from {shortest} to {longest}, such as window = \"7d\""),
            );
        }
        let least_team = written.least_team.unwrap_or(shipped.least_team);
        let refused = if least_team < LEAST_TEAM {
            Some(format!(
                "a load never shows a team or an area of fewer than {LEAST_TEAM} people by name, so no row is one person's; give least_team = {LEAST_TEAM} or more"
            ))
        } else if least_team > MOST_LEAST_TEAM {
            Some(format!(
                "a load's least_team is at most {MOST_LEAST_TEAM}, such as least_team = {LEAST_TEAM}"
            ))
        } else {
            None
        };
        if let Some(refused) = refused {
            self.error(span, &format!("{path}.load.least_team"), refused);
        }
        Some(Load {
            window,
            least_team,
            unknown_teams: written.unknown_teams,
        })
    }

    /// Each team of `[teams]`, by name (ADR-0075).
    pub(super) fn teams(&mut self, value: Option<Value<'_>>) -> Teams {
        let span = value.as_ref().map_or(0..0, Value::span);
        let named = self.named(value, "teams");
        if named.len() > MOST_TEAMS {
            self.error(
                &span,
                "teams",
                format!("a config names at most {MOST_TEAMS} teams"),
            );
        }
        let mut teams = Teams::new();
        for (name, value) in named {
            let path = format!("teams.{name}");
            let span = value.span();
            let Some(file) = self.typed::<TeamFile>(value, &path) else {
                continue;
            };
            match Team::of(&name, &file.members) {
                Ok(team) => {
                    teams.insert(name, team);
                }
                Err(reason) => self.error(&span, &path, reason),
            }
        }
        teams
    }

    /// How the view `file` at `path` reads its advisories, where it shows
    /// the overview (ADR-0067).
    fn advising(
        &mut self,
        file: &ViewFile,
        (path, span): (&str, &Range<usize>),
    ) -> Option<Advising> {
        let repositories = file
            .advisory_repositories
            .map_or(ADVISORY_REPOSITORIES, NonZeroUsize::get);
        if repositories > MOST_ADVISORY_REPOSITORIES {
            self.error(
                span,
                &format!("{path}.advisory_repositories"),
                ADVISORY_MOST.to_owned(),
            );
        }
        let most = file
            .most_advisories
            .map_or(MOST_ADVISORIES, NonZeroUsize::get);
        if most > MOST_ADVISORIES_ALLOWED {
            self.error(
                span,
                &format!("{path}.most_advisories"),
                ADVISORIES_MOST.to_owned(),
            );
        }
        let shown = file.overviews.contains(&OverviewName::Advisories);
        let set = file.advisories_from.is_some()
            || file.advisory_repositories.is_some()
            || file.most_advisories.is_some();
        if !shown && set {
            self.error(span, path, ADVISORIES_UNSHOWN.to_owned());
        }
        shown.then(|| Advising {
            from: match file.advisories_from.unwrap_or_default() {
                AdvisoriesFromFile::Owner => AdvisoriesFrom::Owner,
                AdvisoriesFromFile::Shown => AdvisoriesFrom::Shown,
                AdvisoriesFromFile::Members => AdvisoriesFrom::Members,
            },
            repositories,
            most,
        })
    }

    /// Which repositories the view `file` at `path` reads capacity of,
    /// where it shows the overview.
    fn capacity(
        &mut self,
        file: &ViewFile,
        (path, span): (&str, &Range<usize>),
    ) -> Option<Capacity> {
        let most = file
            .capacity_repositories
            .map_or(CAPACITY_REPOSITORIES, NonZeroUsize::get);
        if most > MOST_CAPACITY_REPOSITORIES {
            self.error(
                span,
                &format!("{path}.capacity_repositories"),
                CAPACITY_MOST.to_owned(),
            );
        }
        let shown = file.overviews.contains(&OverviewName::Capacity);
        if !shown && (file.capacity_from.is_some() || file.capacity_repositories.is_some()) {
            self.error(span, path, CAPACITY_UNSHOWN.to_owned());
        }
        shown.then(|| match file.capacity_from.unwrap_or_default() {
            CapacityFrom::Shown => Capacity::Shown,
            CapacityFrom::Members => Capacity::Members { most },
        })
    }

    /// Each view of `[views]`, and the built-in `queue` over every source
    /// that lists its repository's open pull requests where none replaces
    /// it.
    pub(super) fn views(
        &mut self,
        value: Option<Value<'_>>,
        expanded: Vec<Part<'_>>,
        sources: &BTreeMap<SourceName, Source>,
        tasks: &BTreeMap<String, Task>,
    ) -> BTreeMap<String, ViewConfig> {
        let mut views = BTreeMap::from([(
            BUILT_IN_VIEW.to_owned(),
            ViewConfig {
                view: View::default(),
                sources: queued(sources),
                most: Most::default(),
                decide: BTreeMap::new(),
                mode: ViewMode::default(),
                reconcile: None,
                stated: false,
                conflicts: false,
                queue: false,
                capacity: None,
                advisories: None,
                load: None,
            },
        )]);
        for (path, name, value) in self.sectioned(value, "views", expanded) {
            let span = value.span();
            if let Some(file) = self.typed::<ViewFile>(value, &path) {
                let view = self.view(file, (&path, &span), (sources, tasks));
                views.insert(name, view);
            }
        }
        views
    }

    /// The time `at`, at `path`, writes as "HH:MM".
    fn report_at(&mut self, at: &Spanned<String>, path: &str) -> Option<Time> {
        let read = super::quiet::clock(at.get_ref());
        if read.is_none() {
            self.error(
                &at.span(),
                &format!("{path}.at"),
                format!(
                    "a report begins at a wall-clock time written \"HH:MM\", such as at = \"{}\"",
                    ReportFile::AT
                ),
            );
        }
        read
    }

    /// The schedule `file` writes at `path`, where it is sound.
    fn report_schedule(&mut self, file: &ReportFile, path: &str) -> Option<ReportSchedule> {
        let shipped = ReportSchedule::default();
        let mut sound = true;
        let every = file.every.as_ref().map_or(shipped.every, |every| {
            let length = every.get_ref().0;
            if !(SHORTEST..=DAY).contains(&length) {
                self.error(
                    &every.span(),
                    &format!("{path}.every"),
                    "a report's window lasts from \"1m\" to \"1d\"",
                );
                sound = false;
            }
            length
        });
        let at = match &file.at {
            Some(at) => self.report_at(at, path),
            None => Some(shipped.at),
        };
        let zone = file.zone.as_ref().map_or(Some(shipped.zone), |named| {
            zone(named.get_ref())
                .inspect_err(|_| {
                    self.error(
                        &named.span(),
                        &format!("{path}.zone"),
                        super::quiet::unzoned(named.get_ref(), ReportFile::ZONE),
                    );
                })
                .ok()
        });
        let (true, Some(at), Some(zone)) = (sound, at, zone) else {
            return None;
        };
        Some(ReportSchedule {
            every,
            at,
            days: file.days.iter().map(|day| day.weekday()).collect(),
            zone,
        })
    }

    /// Whether `name`, written at `span` of `path`, is no source's of
    /// `sources`, no app's of `apps` and none of `taken`'s, as a route
    /// names sources, apps, reports and rules alike.
    fn unshared(
        &mut self,
        (name, path, span): (&str, &str, &Range<usize>),
        sources: &BTreeMap<SourceName, Source>,
        apps: &BTreeSet<&str>,
        taken: &[&str],
    ) -> bool {
        let shared = sources.contains_key(&SourceName::new(name))
            || apps.contains(name)
            || taken.contains(&name);
        if shared {
            self.error(
                span,
                path,
                format!(
                    "a source, app, report or rule is named \"{name}\" too; a route names each alike, so give each its own name"
                ),
            );
        }
        !shared
    }

    /// The report `file` writes at `path`, showing one of `views`, where
    /// it is sound.
    fn report(
        &mut self,
        file: &ReportFile,
        path: &str,
        views: &BTreeMap<String, ViewConfig>,
    ) -> Option<Report> {
        let view = file
            .view
            .as_ref()
            .map_or_else(|| BUILT_IN_VIEW.to_owned(), |view| view.get_ref().clone());
        let mut sound = true;
        if let (Some(named), false) = (&file.view, views.contains_key(&view)) {
            let names: Vec<&str> = views.keys().map(String::as_str).collect();
            self.error(
                &named.span(),
                &format!("{path}.view"),
                format!(
                    "no view is named \"{view}\"; the views are {}",
                    list(&names)
                ),
            );
            sound = false;
        }
        let schedule = self.report_schedule(file, path);
        let (true, Some(schedule)) = (sound, schedule) else {
            return None;
        };
        Some(Report { view, schedule })
    }

    /// Each report of `[reports]`, and of each board of `boarded`, showing
    /// one of `views`, its name one no source of `sources`, no app of
    /// `apps` and no other report has.
    pub(super) fn reports(
        &mut self,
        value: Option<Value<'_>>,
        boarded: Vec<Boarded<'_>>,
        views: &BTreeMap<String, ViewConfig>,
        (sources, apps): (&BTreeMap<SourceName, Source>, &BTreeSet<&str>),
    ) -> BTreeMap<String, Report> {
        let written = self.sectioned(value, "reports", boarded);
        let mut reports = BTreeMap::new();
        let mut named: Vec<String> = Vec::new();
        for (path, name, value) in written {
            let span = value.span();
            let Some(file) = self.typed::<ReportFile>(value, &path) else {
                continue;
            };
            let taken: Vec<&str> = named.iter().map(String::as_str).collect();
            let unshared = self.unshared((&name, &path, &span), sources, apps, &taken);
            named.push(name.clone());
            if let (true, Some(report)) = (unshared, self.report(&file, &path, views)) {
                reports.insert(name, report);
            }
        }
        reports
    }

    /// The stages `stages`, written at `path`, where they are sound.
    fn stages(&mut self, stages: &Spanned<Vec<Duration>>, path: &str) -> Option<Stages> {
        let written: Vec<SignedDuration> = stages.get_ref().iter().map(|stage| stage.0).collect();
        let sound = Stages::new(written);
        if sound.is_none() {
            self.error(
                &stages.span(),
                &format!("{path}.stages"),
                format!(
                    "a rule names from 1 to {MOST_STAGES} stages, each a whole second or longer and none twice, such as stages = [\"2d\", \"7d\"]"
                ),
            );
        }
        sound
    }

    /// Whether the rule `file` writes at `path`, spanning `span`, plans
    /// re-runs, where it does something at all: it nudges, plans, alerts on
    /// pull requests leaving the merge queue (ADR-0078), or more than one,
    /// and plans only, a re-run being an operator's (ADR-0065).
    fn reruns(
        &mut self,
        file: &RuleFile,
        (path, span): (&str, &Range<usize>),
    ) -> Option<(bool, usize)> {
        let (rerun, runs) = match &file.flaky {
            Some(flaky) if flaky.get_ref().mode == Some(RerunMode::Apply) => {
                self.error(
                    &flaky.span(),
                    &format!("{path}.flaky.mode"),
                    APPLIED.to_owned(),
                );
                return None;
            }
            Some(flaky) => {
                let runs = flaky.get_ref().runs.map_or(MOST_RUNS, NonZeroUsize::get);
                if runs > MOST_RUNS_ALLOWED {
                    self.error(
                        &flaky.span(),
                        &format!("{path}.flaky.runs"),
                        RUNS.to_owned(),
                    );
                    return None;
                }
                (flaky.get_ref().rerun, runs)
            }
            None => (false, MOST_RUNS),
        };
        let dequeues = file
            .dequeued
            .as_ref()
            .is_some_and(|dequeued| !dequeued.reasons().is_empty());
        let alerts = file.release.as_ref().is_some_and(|release| {
            release.get_ref().ready == Some(true) || release.get_ref().late.is_some()
        });
        if file.stages.is_none() && !rerun && !dequeues && !alerts {
            self.error(span, path, IDLE.to_owned());
            return None;
        }
        Some((rerun, runs))
    }

    /// What the rule `file` writes at `path` alerts on of the release of
    /// `view`, the view it watches, where it is sound: none where it names
    /// no `release`; else a view with a release, and where it alerts late,
    /// at most [`MOST_LATE_DAYS`] days before a due day read from the
    /// release's header or issue rows (ADR-0085).
    fn alerting(
        &mut self,
        file: &RuleFile,
        path: &str,
        view: Option<&ViewConfig>,
    ) -> Option<Alerting> {
        let Some(written) = file.release.as_ref() else {
            return Some(Alerting::default());
        };
        let (span, path) = (written.span(), format!("{path}.release"));
        let Some(release) = view.and_then(|view| view.view.release.as_ref()) else {
            self.error(&span, &path, UNRELEASED.to_owned());
            return None;
        };
        let late = written.get_ref().late;
        if late.is_some_and(|late| late > MOST_LATE_DAYS) {
            self.error(
                &span,
                &format!("{path}.late"),
                format!("release.late is from 0 to {MOST_LATE_DAYS} days, such as late = 7"),
            );
            return None;
        }
        if late.is_some() && release.heading().is_none() {
            self.error(&span, &format!("{path}.late"), UNDATED.to_owned());
            return None;
        }
        Some(Alerting {
            ready: written.get_ref().ready == Some(true),
            late,
        })
    }

    /// Each rule of `written`, as `[rules]` and presets write them, watching one of `views`, its name one no
    /// source of `sources`, no app of `apps`, no report of `reports` and no
    /// other rule has.
    pub(super) fn rules(
        &mut self,
        written: Vec<Part<'_>>,
        views: &BTreeMap<String, ViewConfig>,
        (sources, apps): (&BTreeMap<SourceName, Source>, &BTreeSet<&str>),
        reports: &BTreeMap<String, Report>,
    ) -> BTreeMap<String, Rule> {
        let mut rules = BTreeMap::new();
        let mut named: Vec<String> = reports.keys().cloned().collect();
        for (path, name, value) in written {
            let span = value.span();
            let Some((own, at, watch)) = self.parted(value, &path, &RULE_KEYS) else {
                continue;
            };
            let watch = Spanned::new(at, toml::de::DeValue::Table(watch));
            let file = self.typed::<RuleFile>(own, &path);
            let watch = self.typed::<ReportFile>(watch, &path);
            let taken: Vec<&str> = named.iter().map(String::as_str).collect();
            let unshared = self.unshared((&name, &path, &span), sources, apps, &taken);
            named.push(name.clone());
            let (Some(file), Some(watch)) = (file, watch) else {
                continue;
            };
            let stages = file
                .stages
                .as_ref()
                .map(|stages| self.stages(stages, &path));
            let rerun = self.reruns(&file, (&path, &span));
            let watch = self.report(&watch, &path, views);
            let release = watch
                .as_ref()
                .and_then(|watch| self.alerting(&file, &path, views.get(&watch.view)));
            let sound = stages.as_ref().is_none_or(Option::is_some);
            if let (true, true, Some((rerun, runs)), Some(watch), Some(release)) =
                (unshared, sound, rerun, watch, release)
            {
                let most = file.most.map_or(MOST_NUDGES, NonZeroUsize::get);
                rules.insert(
                    name,
                    Rule {
                        watch,
                        stages: stages.flatten(),
                        most,
                        rerun,
                        runs,
                        dequeued: file
                            .dequeued
                            .as_ref()
                            .map(DequeuedFile::reasons)
                            .unwrap_or_default(),
                        release,
                    },
                );
            }
        }
        rules
    }
}
