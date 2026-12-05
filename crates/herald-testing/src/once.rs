//! A store's options that try each write once, so a backend's own answer
//! is what its store says.

use herald_core::Attempts;
use herald_ports::RecordOptions;

/// Options that try each write and removal once: neither read back after an
/// unreachable store nor tried again after a lost race (ADR-0125).
#[must_use]
pub fn tried_once() -> RecordOptions {
    RecordOptions {
        attempts: Attempts::LEAST,
        ..RecordOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_tried_once_try_each_write_once_where_the_default_tries_more() {
        assert_eq!(tried_once().attempts, Attempts::LEAST);
        assert_ne!(RecordOptions::default().attempts, Attempts::LEAST);
    }
}
