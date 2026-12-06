//! What a config keeps off (`off = true`), loaded and checked with the rest,
//! then taken out of what runs.

use std::collections::BTreeMap;

use super::route::Read;
use crate::config::{App, RouteConfig};
use crate::views::Report;
use crate::{MergeQueue, Off};

/// What is kept off: each of `routes` saying `off = true`, those of
/// `boards` aside, each of `boards`, and each of `merge_queues`; with each
/// route on.
pub(super) fn kept_off(
    routes: Vec<Read>,
    boards: Vec<String>,
    merge_queues: Vec<String>,
) -> (Off, Vec<RouteConfig>) {
    let (off, on): (Vec<Read>, Vec<Read>) = routes.into_iter().partition(|read| read.off);
    let off = Off {
        routes: off
            .into_iter()
            .map(|read| read.config.route.id)
            .filter(|id| !boards.iter().any(|board| board == id.as_str()))
            .collect(),
        boards,
        merge_queues,
    };
    (off, on.into_iter().map(|read| read.config).collect())
}

/// `merge_queues`, `reports` and `apps` with what `off` keeps off taken out:
/// each queue it names, each board's report, and each route it names from
/// those an app announces to.
pub(super) fn taken_out(
    off: &Off,
    merge_queues: &mut BTreeMap<String, MergeQueue>,
    reports: &mut BTreeMap<String, Report>,
    apps: &mut BTreeMap<String, App>,
) {
    merge_queues.retain(|name, _| !off.merge_queues.contains(name));
    reports.retain(|name, _| !off.boards.contains(name));
    for app in apps.values_mut() {
        app.routes.retain(|id| !off.routes.contains(id));
    }
}
