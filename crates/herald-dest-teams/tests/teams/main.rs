//! Microsoft Teams against its fixtures: each delivery of a webhook and a
//! bot replayed, what its config and the doctor's probe make of it, and
//! what a bot takes of each activity Teams posts to it.

#[cfg(test)]
use herald_core::Announcement;

/// The sample announcement in two messages of a destination whose texts
/// hold `text` bytes: a paragraph filling the first, then "- the gate".
#[cfg(test)]
fn in_two(text: usize) -> Announcement {
    Announcement {
        markdown: format!("{}\n\n- the gate\n", "a".repeat(text)),
        ..herald_testing::sample::announcement()
    }
}

#[cfg(test)]
mod bot;
#[cfg(test)]
mod config;
#[cfg(test)]
mod interact;
#[cfg(test)]
mod parted;
#[cfg(test)]
mod pressed;
#[cfg(test)]
mod replay;
#[cfg(test)]
mod subscribe;
#[cfg(test)]
mod told;
