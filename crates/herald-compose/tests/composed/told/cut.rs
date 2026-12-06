use std::collections::BTreeSet;

use herald_config::Level;
use herald_flows::{Remembered, Sweep};

use super::swept;

#[test]
fn a_poll_cut_at_its_most_pages_says_so_as_a_warning() {
    let told = swept(Sweep::Polled {
        first: false,
        begun: BTreeSet::new(),
        cut: true,
        found: 120,
        announced: Vec::new(),
        cursor: Remembered::Advanced,
        remembers: 120,
    });
    let lines: Vec<(Level, &str)> = told
        .iter()
        .map(|told| (told.level, told.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (Level::Info, "gate: 120 found, 0 new"),
            (
                Level::Warn,
                "gate: a listing stopped at the most pages one poll reads before it reached what the poll before had read; raise the source's pages, or poll it more often"
            ),
            (Level::Debug, "gate: seen and remembered: 120"),
        ]
    );
}
