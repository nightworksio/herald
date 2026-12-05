//! What a config keeps off: each route, board and merge queue that says
//! `off = true`, loaded and checked as though it were on, and never acting.

use herald_core::RouteId;

/// What a config keeps off, each by its name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Off {
    /// The routes, boards' own aside: none announces anything.
    pub routes: Vec<RouteId>,
    /// The boards: none reads its view or posts its report.
    pub boards: Vec<String>,
    /// The merge queues: none takes a step.
    pub merge_queues: Vec<String>,
}
