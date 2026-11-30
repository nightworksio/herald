//! A route's buttons that act: `act`, `offer_lasts`, `confirm` and
//! `snooze`, each read against what its destination can do (ADR-0098,
//! ADR-0105).

use std::collections::BTreeSet;
use std::ops::Range;

use herald_core::{
    Act, Acting, Duration, OFFER_LASTS, OFFER_LASTS_MOST, SNOOZE, SNOOZE_LONGEST, SNOOZE_MOST,
    SNOOZE_SHORTEST,
};
use herald_kinds::Destination;
use jiff::SignedDuration;
use toml::Spanned;

use crate::file::RouteFile;
use crate::load::Loader;

impl Loader<'_> {
    /// The buttons the route at `path` offers on the destination `reached`,
    /// where it offers any; each key written as it must not be is named.
    pub(super) fn acting(
        &mut self,
        route: &RouteFile,
        (path, span): (&str, &Range<usize>),
        reached: &Destination,
    ) -> Option<Acting> {
        let (act, lasts) = (route.act.clone(), route.offer_lasts.clone());
        let (confirm, snooze) = (route.confirm.clone(), route.snooze.clone());
        let Some(act) = act.filter(|act| !act.get_ref().is_empty()) else {
            for (key, spanned) in [
                ("offer_lasts", lasts.map(|lasts| lasts.span())),
                ("confirm", confirm.map(|confirm| confirm.span())),
                ("snooze", snooze.map(|snooze| snooze.span())),
            ] {
                if let Some(at) = spanned {
                    self.error(
                        &at,
                        &format!("{path}.{key}"),
                        "the route offers no button that acts; drop it, or give act",
                    );
                }
            }
            return None;
        };
        let act_span = act.span();
        if let Err(why) = reached.workspace() {
            self.error(&act_span, &format!("{path}.act"), why);
            return None;
        }
        let lasts = match lasts {
            None => OFFER_LASTS,
            Some(lasts) if lasts.get_ref().0 > OFFER_LASTS_MOST => {
                self.error(
                    &lasts.span(),
                    &format!("{path}.offer_lasts"),
                    format!(
                        "an offer lasts at most {}",
                        Duration(OFFER_LASTS_MOST).written()
                    ),
                );
                return None;
            }
            Some(lasts) => lasts.into_inner().0,
        };
        let mut acts = act.into_inner();
        let given = acts.len();
        acts.sort_unstable();
        acts.dedup();
        if acts.len() < given {
            self.error(span, &format!("{path}.act"), "each button is named once");
            return None;
        }
        let signs_in = acts
            .iter()
            .flat_map(|act| act.verbs())
            .any(|verb| verb.signs_in());
        if signs_in && !reached.answers_buttons() {
            self.error(
                &act_span,
                &format!("{path}.act"),
                format!(
                    "a {} destination answers a press with no button, so a press that signs in at the forge cannot be finished; offer review alone",
                    reached.kind()
                ),
            );
            return None;
        }
        let confirm = match confirm {
            Some(confirm) if reached.confirms() => {
                self.error(
                    &confirm.span(),
                    &format!("{path}.confirm"),
                    format!(
                        "a {} destination opens its own confirm dialog; drop confirm",
                        reached.kind()
                    ),
                );
                return None;
            }
            Some(confirm) if !signs_in => {
                self.error(
                    &confirm.span(),
                    &format!("{path}.confirm"),
                    "the route offers no button that is confirmed; drop it, or give act a button but review",
                );
                return None;
            }
            confirm => confirm.map(Spanned::into_inner).unwrap_or_default(),
        };
        let snooze = self.snoozing(snooze, acts.contains(&Act::Snooze), path)?;
        Some(Acting {
            acts,
            lasts,
            confirm,
            snooze,
        })
    }

    /// The lengths a snooze of the route at `path` offers, where `offered`
    /// says it offers a snooze; each bound `snooze` breaks is named
    /// (ADR-0105).
    fn snoozing(
        &mut self,
        snooze: Option<Spanned<Vec<Duration>>>,
        offered: bool,
        path: &str,
    ) -> Option<Vec<SignedDuration>> {
        let key = format!("{path}.snooze");
        let Some(snooze) = snooze else {
            return Some(if offered { SNOOZE.to_vec() } else { Vec::new() });
        };
        let at = snooze.span();
        let lengths: Vec<SignedDuration> = snooze
            .into_inner()
            .into_iter()
            .map(|length| length.0)
            .collect();
        let why = if !offered {
            Some("the route offers no snooze; drop it, or give act \"snooze\"".to_owned())
        } else if !(1..=SNOOZE_MOST).contains(&lengths.len()) {
            Some(format!("a snooze offers 1 to {SNOOZE_MOST} lengths"))
        } else if lengths.iter().collect::<BTreeSet<_>>().len() < lengths.len() {
            Some("each length is named once".to_owned())
        } else if lengths.iter().any(|length| {
            length.as_secs() % 3600 != 0 || !(SNOOZE_SHORTEST..=SNOOZE_LONGEST).contains(length)
        }) {
            Some(format!(
                "a snooze lasts whole hours from {} to {}",
                Duration(SNOOZE_SHORTEST).written(),
                Duration(SNOOZE_LONGEST).written()
            ))
        } else {
            None
        };
        match why {
            Some(why) => {
                self.error(&at, &key, why);
                None
            }
            None => Some(lengths),
        }
    }
}
