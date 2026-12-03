//! The key the status page's links are signed under, made once and kept in
//! the store (ADR-0099 decision 6).

use std::fmt;

use serde::{Deserialize, Serialize};

/// The key the status page's links are signed under: 256 random bits in
/// lowercase hex.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkKey {
    /// The key.
    pub key: String,
}

impl fmt::Debug for LinkKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkKey")
            .field("key", &"<redacted>")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_key_is_never_printed() {
        let key = LinkKey {
            key: "ab".repeat(32),
        };
        assert_eq!(format!("{key:?}"), "LinkKey { key: \"<redacted>\" }");
    }
}
