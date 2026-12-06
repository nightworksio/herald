//! The attribute a route mentions one person by: a text attribute every
//! kind it takes carries (ADR-0115).

use std::collections::BTreeSet;
use std::ops::Range;

use herald_core::{AttributeType, Kind};

use crate::load::{Loader, list};

impl Loader<'_> {
    /// Whether `attribute`, which the route at `path` and `span` mentions a
    /// person by where it names one, is a text attribute of every kind of
    /// the route's `taken`.
    pub(super) fn people_mentioned(
        &mut self,
        attribute: Option<&str>,
        taken: &BTreeSet<Kind>,
        (path, span): (&str, &Range<usize>),
    ) -> bool {
        let Some(attribute) = attribute else {
            return true;
        };
        let lacking: Vec<&str> = taken
            .iter()
            .filter(|kind| {
                self.specs
                    .get(kind)
                    .and_then(|spec| spec.attributes.get(attribute))
                    .is_none_or(|spec| spec.ty != AttributeType::Text)
            })
            .map(Kind::as_str)
            .collect();
        if lacking.is_empty() {
            return true;
        }
        self.error(
            span,
            &format!("{path}.mentions.people"),
            format!(
                "the route takes {} events, which carry no text attribute \"{attribute}\"; name a text attribute every kind it takes declares, or take only kinds that carry it",
                list(&lacking)
            ),
        );
        false
    }
}
