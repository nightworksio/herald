//! How much a source's cursor holds, which a store fits its records to.

/// How much a source's cursor holds: every identity its source lists, or
/// the newest few beside every one a poll lists by identity alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remembers {
    /// The most identities it remembers.
    pub identities: usize,
    /// The most bytes one identity takes in a record.
    pub each: usize,
    /// The key of the source's table that bounds `identities`.
    pub key: &'static str,
    /// What chose `identities`.
    pub bound: Bound,
    /// How many identities each one `key` names stands for.
    pub per: usize,
    /// The most bytes it holds beside its identities whatever `key` names.
    pub beside: usize,
    /// The other keys of the source's table that bound `beside`.
    pub besides: &'static [&'static str],
    /// Whether it remembers every identity its source lists, which a store
    /// that keeps no cursor cannot hold.
    pub every: bool,
}

/// What chose how many identities a source's cursor holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// The source's options, which a store keeping smaller records refuses.
    Named,
    /// The kind's default, which a store keeping smaller records lowers.
    Default,
    /// The store, as the most its records hold.
    Fitted,
}

impl Bound {
    /// What chose the bound: the store where it `fitted` the cursor, else
    /// the source's options where they `named` one, else the kind's
    /// default.
    #[must_use]
    pub const fn of(fitted: bool, named: bool) -> Self {
        if fitted {
            Self::Fitted
        } else if named {
            Self::Named
        } else {
            Self::Default
        }
    }
}

impl Remembers {
    /// The most bytes a cursor remembering `identities` takes in a record,
    /// what else it holds counted as [`Remembers::REST`] and `beside`.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.identities
            .saturating_mul(self.each)
            .saturating_add(self.beside)
            .saturating_add(Self::REST)
    }

    /// Whether a cursor remembering its identities fits in `most` bytes.
    #[must_use]
    pub const fn fits(&self, most: usize) -> bool {
        self.bytes() <= most
    }

    /// The most identities whose cursor fits in `most` bytes.
    #[must_use]
    pub const fn fitting(&self, most: usize) -> usize {
        match most
            .saturating_sub(Self::REST)
            .saturating_sub(self.beside)
            .checked_div(self.each)
        {
            Some(fitting) => fitting,
            None => usize::MAX,
        }
    }

    /// The most `key` may name for a cursor to fit in `most` bytes.
    #[must_use]
    pub const fn named(&self, most: usize) -> usize {
        match self.fitting(most).checked_div(self.per) {
            Some(named) => named,
            None => usize::MAX,
        }
    }

    /// The most bytes a cursor holds beside its identities: its validators,
    /// project and marks, and the record's own key and seal.
    pub const REST: usize = 4096;

    /// The most bytes a tag or another item's name takes in an identity,
    /// with what quotes and separates it in a record: 128 characters, the
    /// most an OCI tag holds (ADR-0042).
    pub const NAME: usize = 128 + 5;

    /// The most bytes an image's or a repository's path takes in an
    /// identity where its source does not name it (ADR-0042).
    pub const PATH: usize = 255;
}
