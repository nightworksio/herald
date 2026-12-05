//! What a route renders with: the template its `templates` gives its
//! destination's dialect, its `template`, or else the one herald ships for
//! each kind it takes (ADR-0088, ADR-0095).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use herald_core::{Kind, Rendering, TemplateName};
use toml::Spanned;

use crate::file::RouteFile;
use crate::load::templates::Written;
use crate::load::{Loader, list};
use crate::shipped::kind_template;

/// A template a route renders with, and where its parts are written.
pub(in crate::load) struct Rendered {
    pub(in crate::load) template: TemplateName,
    pub(in crate::load) title_span: Range<usize>,
    pub(in crate::load) body_span: Range<usize>,
    pub(in crate::load) title_path: String,
    pub(in crate::load) body_path: String,
}

impl Rendered {
    /// The template `template`, written as `written` says.
    fn of(template: TemplateName, written: &Written) -> Self {
        Self {
            template,
            title_span: written.title.span(),
            body_span: written.body.span(),
            title_path: written.title_path.clone(),
            body_path: written.body_path.clone(),
        }
    }
}

/// What a route renders each event it takes with.
pub(in crate::load) enum Renders {
    /// One template, for every event.
    One(Rendered),
    /// The template herald ships for each kind, for every kind it takes.
    Kinds(BTreeMap<Kind, Rendered>),
}

impl Renders {
    /// The template an event of `kind` is rendered with, where there is one.
    pub(in crate::load) fn of(&self, kind: &Kind) -> Option<&Rendered> {
        match self {
            Self::One(rendered) => Some(rendered),
            Self::Kinds(kinds) => kinds.get(kind),
        }
    }

    /// What the route renders with, as the core reads it.
    pub(super) fn rendering(&self) -> Rendering {
        match self {
            Self::One(rendered) => Rendering::Template(rendered.template.clone()),
            Self::Kinds(kinds) => Rendering::Kinds(
                kinds
                    .iter()
                    .map(|(kind, rendered)| (kind.clone(), rendered.template.clone()))
                    .collect(),
            ),
        }
    }
}

/// What a route's keys say it renders with, before the kinds it takes are
/// known.
pub(super) enum Chosen {
    /// The template its keys name.
    Given(Rendered),
    /// None named: the one herald ships for each kind.
    Kinds,
}

impl Loader<'_> {
    /// What `route` renders with on a destination writing `dialect`: the
    /// template its `templates` gives that dialect, else its `template`,
    /// each where `templates` has the one it names, else the one herald
    /// ships for each kind; nothing where it is a route to a feed, which
    /// renders none.
    ///
    /// # Errors
    ///
    /// When a route to a feed names a template, its `templates` keys a
    /// dialect no destination kind writes, or `templates` has not one it
    /// names.
    pub(super) fn rendered(
        &mut self,
        route: &RouteFile,
        (path, dialect): (&str, &str),
        feeds: bool,
        templates: &BTreeMap<TemplateName, Written>,
    ) -> Result<Option<Chosen>, ()> {
        let key = format!("{path}.template");
        let dialected = self.dialected(route, path, feeds, templates);
        if feeds {
            let Some(given) = &route.template else {
                return dialected.map(|_| None);
            };
            self.error(&given.span(), &key, "a herald feed or push carries each event as an envelope and renders no template; remove template");
            return Err(());
        }
        let own = route
            .template
            .as_ref()
            .map(|given| self.template_named(given, &key, templates).ok_or(()))
            .transpose();
        let given = dialected?.remove(dialect).or(own?);
        Ok(Some(given.map_or(Chosen::Kinds, Chosen::Given)))
    }

    /// What a route that `chose` so, written at `path` and `span`, renders
    /// each kind of `taken` with: where it names no template, the one
    /// herald ships for each kind, as `templates` holds it; nothing where
    /// it renders none.
    ///
    /// # Errors
    ///
    /// When it names none and herald ships none for a kind it takes.
    pub(super) fn renders(
        &mut self,
        chose: Option<Chosen>,
        taken: &BTreeSet<Kind>,
        (path, span): (&str, &Range<usize>),
        templates: &BTreeMap<TemplateName, Written>,
    ) -> Result<Option<Renders>, ()> {
        match chose {
            None => Ok(None),
            Some(Chosen::Given(rendered)) => Ok(Some(Renders::One(rendered))),
            Some(Chosen::Kinds) => self.shipped_for(taken, (path, span), templates).map(Some),
        }
    }

    /// The template herald ships for each kind of `taken`, as `templates`
    /// holds it, for the route written at `path` and `span`.
    ///
    /// # Errors
    ///
    /// When herald ships none for a kind of `taken`.
    fn shipped_for(
        &mut self,
        taken: &BTreeSet<Kind>,
        (path, span): (&str, &Range<usize>),
        templates: &BTreeMap<TemplateName, Written>,
    ) -> Result<Renders, ()> {
        let unshipped: Vec<&str> = taken
            .iter()
            .filter(|kind| kind_template(kind).is_none())
            .map(Kind::as_str)
            .collect();
        if !unshipped.is_empty() {
            self.error(
                span,
                &format!("{path}.template"),
                format!(
                    "herald ships no template for {}, which the route takes; give the template the route renders with: template = \"<name>\", or take only kinds herald ships one for",
                    list(&unshipped)
                ),
            );
            return Err(());
        }
        Ok(Renders::Kinds(
            taken
                .iter()
                .filter_map(|kind| {
                    let name = kind_template(kind)?.name();
                    let written = templates.get(&name)?;
                    Some((kind.clone(), Rendered::of(name, written)))
                })
                .collect(),
        ))
    }

    /// The template `route`'s `templates` gives each dialect, each keyed by
    /// a dialect a destination kind writes and naming a template of
    /// `templates`.
    ///
    /// # Errors
    ///
    /// When it gives a route to a feed any, keys a dialect no destination
    /// kind writes, or names a template `templates` has not.
    fn dialected(
        &mut self,
        route: &RouteFile,
        path: &str,
        feeds: bool,
        templates: &BTreeMap<TemplateName, Written>,
    ) -> Result<BTreeMap<String, Rendered>, ()> {
        let dialects = self.kinds.dialects();
        let mut sound = true;
        let mut dialected = BTreeMap::new();
        for (dialect, given) in &route.templates {
            let key = format!("{path}.templates.{dialect}");
            if feeds {
                self.error(&given.span(), &key, "a herald feed or push carries each event as an envelope and renders no template; remove templates");
                return Err(());
            }
            if !dialects.contains(&dialect.as_str()) {
                self.error(
                    &given.span(),
                    &key,
                    format!(
                        "no destination kind writes a dialect named \"{dialect}\"; the dialects are {}",
                        list(&dialects)
                    ),
                );
                sound = false;
            } else if let Some(rendered) = self.template_named(given, &key, templates) {
                dialected.insert(dialect.clone(), rendered);
            } else {
                sound = false;
            }
        }
        sound.then_some(dialected).ok_or(())
    }

    /// The template `given` names, written at `key`, where `templates` has
    /// it; else the error naming those it has.
    fn template_named(
        &mut self,
        given: &Spanned<String>,
        key: &str,
        templates: &BTreeMap<TemplateName, Written>,
    ) -> Option<Rendered> {
        let template = TemplateName::new(given.get_ref());
        let Some(written) = templates.get(&template) else {
            let names: Vec<&str> = templates.keys().map(TemplateName::as_str).collect();
            self.error(
                &given.span(),
                key,
                format!(
                    "no template is named \"{}\"; the templates are {}",
                    given.get_ref(),
                    list(&names)
                ),
            );
            return None;
        };
        Some(Rendered::of(template, written))
    }
}
