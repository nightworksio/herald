//! Matrix against its fixtures: the doctor's probe, each delivery replayed and the line a press's step is told in.

#[cfg(test)]
mod audience;
#[cfg(test)]
mod dotted;
#[cfg(test)]
mod marked;
#[cfg(test)]
mod parted;
#[cfg(test)]
mod probe;
#[cfg(test)]
mod replay;
#[cfg(test)]
mod told;

/// The letters of the paragraph that fills a Matrix message, which holds it
/// twice, as its body and its HTML.
#[cfg(test)]
const FILLING: usize = 8_188;

/// The sample announcement, or where `step` is of a second message, the one
/// in two messages.
#[cfg(test)]
fn announced(step: &herald_core::Step) -> herald_core::Announcement {
    match step {
        herald_core::Step::Chunk(_) | herald_core::Step::Edit { part: 1.., .. } => {
            herald_testing::sample::in_two(FILLING)
        }
        _ => herald_testing::sample::announcement(),
    }
}
