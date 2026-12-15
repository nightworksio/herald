use herald_core::Attempts;

use crate::Heard;
use lunarlight_secret::Secret;

/// How a store keeps its records, beside its kind's own options: the key
/// it seals them with, where there is one (ADR-0005), how many times it
/// tries a write that lost a race to an unrelated write or that met an
/// unreachable store and was read back as not made (ADR-0125), and what
/// hears each kind of record it reads and writes (ADR-0089).
#[derive(Debug, Clone, Default)]
pub struct RecordOptions {
    /// The key every record is sealed with.
    pub seal: Option<Secret<String>>,
    /// How many times a write that lost a race, or that met an unreachable
    /// store and was read back as not made, is tried.
    pub attempts: Attempts,
    /// What hears each kind of record it reads and writes.
    pub heard: Heard,
}
