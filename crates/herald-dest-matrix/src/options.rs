use herald_core::{PinLookups, ReadBack, SecretRef, Symbols, WaitOptions};
use lunarlight_chat::MOST_PLACE_BYTES;

use crate::interactions::Interactions;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How a Matrix destination is reached, as `[destinations.*]` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DestinationOptions {
    /// The homeserver's base URL, such as `https://matrix.org`.
    #[schemars(example = "https://matrix.org")]
    pub homeserver: String,
    /// The secret holding the bot account's access token.
    pub token: SecretRef,
    /// How it takes commands, where it takes any.
    pub interactions: Option<Interactions>,
    /// How many pages of its own posts it reads back for their markers,
    /// from 1 to 20; 5 where unset.
    pub read_back: Option<ReadBack>,
    /// How many of the room's pins it looks up, one request each, as it
    /// finds a route's earlier pins, from 1 to 100; 25 where unset.
    pub pin_lookups: Option<PinLookups>,
    /// The characters its posts write where its markup has none: a task
    /// done and to do, a rule and a text list's bullet.
    pub symbols: Option<Symbols>,
    /// How long it waits before sending again where the homeserver answers that it
    /// is unwell or limited and names no wait.
    pub waits: Option<WaitOptions>,
}

/// What a route says about Matrix alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RouteOptions {
    /// The room's id, such as `!abcdefg:matrix.org`, which the bot has
    /// joined.
    #[schemars(example = "!abcdefg:matrix.org")]
    pub room: String,
}

impl RouteOptions {
    /// Whether the room is written as a room id: `!`, a local part, `:` and
    /// a server, in printable ASCII and at most as many bytes as a request
    /// may name.
    ///
    /// # Errors
    ///
    /// When it is not, naming the fix.
    pub fn check(&self) -> Result<(), String> {
        let sound = self.room.len() <= MOST_PLACE_BYTES
            && self.room.bytes().all(|byte| byte.is_ascii_graphic())
            && self
                .room
                .strip_prefix('!')
                .and_then(|rest| rest.split_once(':'))
                .is_some_and(|(local, server)| !local.is_empty() && !server.is_empty());
        if sound {
            Ok(())
        } else {
            Err(format!(
                "\"{}\" is not a room id; give the room's id, such as \"!abcdefg:matrix.org\", from its settings",
                self.room
            ))
        }
    }
}

/// The room id standing in for the config's `n`th placeholder (ADR-0006).
pub(crate) fn room_stand_in(n: usize) -> String {
    format!("!{}:{}", herald_kinds::named(n), herald_kinds::domain(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stand_in_is_a_room_id_as_matrix_writes_one() {
        for n in [0, 41, 99_999] {
            let route = RouteOptions {
                room: room_stand_in(n),
            };
            assert_eq!(route.check(), Ok(()));
        }
    }
}
