//! `[boards.*]` (ADR-0056): each board a report and a living route to it,
//! read as `[reports.*]` and `[[routes]]` read them.

use std::borrow::Cow;

use toml::Spanned;
use toml::de::{DeArray, DeValue};

use super::{Loader, Value};
use crate::views::{BOARD_KEYS, QUEUE_TEMPLATE, REPORT_KEYS};

/// A report, as where it is written, its name and its keys.
pub(super) type Boarded<'i> = (String, String, Value<'i>);

/// A board's route, as where it is written and its keys.
pub(super) type BoardRoute<'i> = (String, Value<'i>);

/// The boards a config writes: each one's report and living route, after
/// those presets wrote, and the names of those kept off.
pub(super) struct Boards<'i> {
    /// Each report, those presets wrote first.
    pub(super) reports: Vec<Boarded<'i>>,
    /// Each board's route, those presets wrote first.
    pub(super) routes: Vec<BoardRoute<'i>>,
    /// The name of each board kept off.
    pub(super) off: Vec<String>,
}

impl Loader<'_> {
    /// Each board of `[boards]`: its report, and its living route, whose
    /// id is the board's name, whose one source is its report, and which
    /// renders `herald:queue` where it names no template; each after
    /// `reports` and `routes`, which presets wrote.
    pub(super) fn boards<'i>(
        &mut self,
        value: Option<Value<'i>>,
        (mut reports, mut routes): (Vec<Boarded<'i>>, Vec<BoardRoute<'i>>),
    ) -> Boards<'i> {
        let mut off = Vec::new();
        for (name, value) in self.named(value, "boards") {
            let path = format!("boards.{name}");
            let span = value.span();
            let Some((report, _, mut route)) = self.parted(value, &path, &REPORT_KEYS) else {
                continue;
            };
            let named: Vec<String> = BOARD_KEYS
                .into_iter()
                .filter(|key| route.contains_key(*key))
                .map(str::to_owned)
                .collect();
            if !named.is_empty() {
                self.error(
                    &span,
                    &path,
                    format!(
                        "a board is its own living route to its own report, so it names no {}",
                        named.join(", ")
                    ),
                );
                continue;
            }
            if route
                .get("off")
                .is_some_and(|kept| matches!(kept.get_ref(), DeValue::Boolean(true)))
            {
                off.push(name.clone());
            }
            let spanned = |value: DeValue<'i>| Spanned::new(span.clone(), value);
            let text = |text: String| spanned(DeValue::String(Cow::Owned(text)));
            let key = |key: &'static str| Spanned::new(span.clone(), Cow::Borrowed(key));
            let mut sources = DeArray::new();
            sources.push(text(name.clone()));
            route.insert(key("id"), text(name.clone()));
            route.insert(key("sources"), spanned(DeValue::Array(sources)));
            route.insert(key("living"), spanned(DeValue::Boolean(true)));
            if !route.contains_key("template") {
                route.insert(key("template"), text(QUEUE_TEMPLATE.to_owned()));
            }
            reports.push((path.clone(), name, report));
            routes.push((path, spanned(DeValue::Table(route))));
        }
        Boards {
            reports,
            routes,
            off,
        }
    }
}
