//! What a run does with the config (ADR-0006).

/// What a run does, and so which of the config's secrets it reads
/// (ADR-0006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uses {
    /// A run that announces, keeps house or decides follows: each
    /// destination's credential and the marker key.
    Announces,
    /// A run that polls: those, and each source's token.
    Polls,
    /// A run that serves: every secret the config names, those each
    /// destination answers commands with and each webhook is signed with
    /// among them.
    Serves,
    /// A run that reads or steps the merge queues: the token of each
    /// source a queue merges in, or the private key of the GitHub App it
    /// reads as, alone; a step reads its queue's write credential as it
    /// takes it (ADR-0087).
    Merges,
    /// A command that reads its sources and what herald keeps, and
    /// announces nothing: each source's token, or the private key of the
    /// GitHub App it reads as, and each model's key.
    Reads,
    /// A command that reads or writes what herald keeps, and reads no
    /// source and announces nothing: no secret beside its store's.
    Keeps,
}

impl Uses {
    /// Every use, once each.
    pub const ALL: [Self; 6] = [
        Self::Announces,
        Self::Polls,
        Self::Serves,
        Self::Merges,
        Self::Reads,
        Self::Keeps,
    ];

    /// Whether a run that so uses the config may announce: reach its
    /// destinations, sign markers and write the instance's documents.
    #[must_use]
    pub const fn announces(self) -> bool {
        matches!(self, Self::Announces | Self::Polls | Self::Serves)
    }

    /// Whether a run that so uses the config asks its models.
    #[must_use]
    pub const fn asks(self) -> bool {
        matches!(self, Self::Polls | Self::Serves | Self::Reads)
    }

    /// Whether a run that so uses the config registers a webhook on each
    /// member of an owner source that has none.
    #[must_use]
    pub const fn registers(self) -> bool {
        matches!(self, Self::Polls | Self::Serves)
    }
}
