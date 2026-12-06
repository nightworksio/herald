//! What doctor says of what the config keeps off: each route, board and
//! merge queue that says `off = true`, loaded and checked, and never acting.

use herald_config::Config;

/// A note for each route, board and merge queue `config` keeps off.
pub(super) fn kept_off(config: &Config, notes: &mut Vec<String>) {
    let off = &config.off;
    notes.extend(off.routes.iter().map(|id| {
        format!(
            "The route {} is off: it is loaded and checked, and announces nothing.",
            id.as_str()
        )
    }));
    notes.extend(off.boards.iter().map(|name| {
        format!("The board {name} is off: it is loaded and checked, and neither reads its view nor posts its report.")
    }));
    notes.extend(off.merge_queues.iter().map(|name| {
        format!("The merge queue {name} is off: it is loaded and checked, and takes no step.")
    }));
}
