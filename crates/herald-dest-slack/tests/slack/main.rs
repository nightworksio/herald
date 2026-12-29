//! Slack against its fixtures: the doctor's probe and each delivery replayed.

#[cfg(test)]
mod audience;
#[cfg(test)]
mod declines;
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

/// The button, labelled `label`, that subscribes to the sample announcement's
/// project.
#[cfg(test)]
fn subscribing(label: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "button",
        "action_id": herald_dest_slack::SUBSCRIBE,
        "value": "php-mutation-gate",
        "text": { "type": "plain_text", "text": label },
    })
}

/// The sample announcement, or where `step` is of a second message, the one
/// in two messages.
#[cfg(test)]
fn announced(step: &herald_core::Step) -> herald_core::Announcement {
    match step {
        herald_core::Step::Chunk(_) | herald_core::Step::Edit { part: 1.., .. } => {
            herald_testing::sample::in_two(herald_dest_slack::profile(true).limits.text)
        }
        _ => herald_testing::sample::announcement(),
    }
}
