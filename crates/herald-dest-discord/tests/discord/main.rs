//! Discord against its fixtures: buttons, the doctor's probe, the bot's permissions and the lines it tells a press's step in, and each delivery replayed.

#[cfg(test)]
mod audience;
#[cfg(test)]
mod buttons;
#[cfg(test)]
mod marked;
#[cfg(test)]
mod parted;
#[cfg(test)]
mod permissions;
#[cfg(test)]
mod probe;
#[cfg(test)]
mod replay;
#[cfg(test)]
mod told;

/// The sample announcement, or where `step` is of a second message, the one
/// in two messages.
#[cfg(test)]
fn announced(step: &herald_core::Step) -> herald_core::Announcement {
    match step {
        herald_core::Step::Chunk(_) | herald_core::Step::Edit { part: 1.., .. } => {
            herald_testing::sample::in_two(herald_dest_discord::profile(true, false).limits.text)
        }
        _ => herald_testing::sample::announcement(),
    }
}
