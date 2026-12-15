//! Every kind of record a store holds: what each record of it is, its
//! fields, the settings that bound how long it is kept and what of it is
//! sealed (ADR-0100).

use herald_core::RecordKind;
use herald_ports::Held;

use crate::switched;

/// One kind of record a store holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// The kind.
    pub held: Held,
    /// Each record of it, by the name the code gives it, with its fields.
    pub records: &'static [Fields],
    /// How long it is kept: each setting that bounds it and its default;
    /// none where no setting does.
    pub kept: &'static [&'static str],
    /// What of it is encrypted beyond the seal every record of a store with
    /// a `key` carries; empty where nothing is.
    pub encrypted: &'static str,
    /// A secret of it kept with no encryption beyond that seal, and why;
    /// empty where it holds none.
    pub unencrypted: &'static str,
    /// A fact of what it holds that its fields' names alone do not tell,
    /// and who is shown it, as a sentence; empty where there is none.
    pub noted: &'static str,
}

/// A record and its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fields {
    /// The record, as the code names it.
    pub name: &'static str,
    /// Its fields.
    pub fields: &'static [&'static str],
}

impl Record {
    /// The kind `[store] keeps` names that a store keeps it only for; none
    /// where every store that keeps records keeps it.
    #[must_use]
    pub fn switch(&self) -> Option<RecordKind> {
        switched(self.held)
    }
}

const NOTHING: &str = "";

/// Every kind of record, in the order a store's accessors list them.
pub const RECORDS: &[Record] = &[
    Record {
        held: Held::Ledger,
        records: &[Fields {
            name: "Entry",
            fields: &[
                "key",
                "records",
                "lease",
                "wanted",
                "claimed",
                "found",
                "revision",
                "group",
                "withdrawn",
                "source",
                "replacing",
                "strays",
            ],
        }],
        kept: &[
            "`store.keep_ledger`, \"90d\" after a run last claimed it or marked it found again",
        ],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Cursors,
        records: &[
            Fields {
                name: "Cursor",
                fields: &[
                    "seen",
                    "etag",
                    "last_modified",
                    "project",
                    "signals",
                    "tagged",
                    "notes",
                    "packages",
                    "listings",
                    "ids",
                    "newest",
                    "ahead",
                    "sequence",
                    "log",
                    "proved",
                    "projects",
                    "advised",
                    "pending",
                    "verdicts",
                    "polled",
                    "reached",
                    "unpublished",
                    "began",
                    "signals_began",
                ],
            },
            Fields {
                name: "Membership",
                fields: &[
                    "repository",
                    "discovered",
                    "left",
                    "cursor",
                    "collides",
                    "hooked",
                ],
            },
            Fields {
                name: "Listing",
                fields: &[
                    "owner",
                    "pages",
                    "first",
                    "listed",
                    "fingerprint",
                    "file",
                    "events",
                    "stale",
                ],
            },
            Fields {
                name: "Standings",
                fields: &["sources", "failed", "since", "cut"],
            },
        ],
        kept: &["a departed member's `Membership`: `sources.<name>.keep_members`, \"30d\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Schedules,
        records: &[Fields {
            name: "Schedule",
            fields: &["key", "route", "thread", "chore", "due"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Subscriptions,
        records: &[Fields {
            name: "Subscription",
            fields: &["destination", "project", "subscriber", "inbox", "pending"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Pins,
        records: &[Fields {
            name: "pinned post",
            fields: &["post id"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Deliveries,
        records: &[Fields {
            name: "admitted delivery",
            fields: &["delivery id", "admitted at"],
        }],
        kept: &["`store.keep_deliveries`, \"7d\", at least \"3d\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Notes,
        records: &[Fields {
            name: "Published",
            fields: &["actor", "key", "note", "at"],
        }],
        kept: &["`store.keep_notes`, \"forever\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Latest,
        records: &[Fields {
            name: "Latest",
            fields: &["project", "newest", "stable", "routes"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Inboxes,
        records: &[Fields {
            name: "State",
            fields: &["attempted at", "landed"],
        }],
        kept: &["with its ledger entry: `store.keep_ledger`, \"90d\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Positions,
        records: &[Fields {
            name: "session position",
            fields: &["position"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Pending,
        records: &[Fields {
            name: "Pending",
            fields: &["hold", "events", "opened", "due", "closed", "landed"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Tokens,
        records: &[Fields {
            name: "KeptToken",
            fields: &["name", "sealed", "expires"],
        }],
        kept: &[],
        encrypted: "`sealed`: the token, AES-256-GCM under a key HKDF-SHA256 derives from a secret",
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Published,
        records: &[
            Fields {
                name: "PublishedKeys",
                fields: &["sequence", "keys"],
            },
            Fields {
                name: "Publication",
                fields: &["sequence", "published", "files", "commit"],
            },
            Fields {
                name: "Feed",
                fields: &["newest", "items"],
            },
            Fields {
                name: "PeerKeys",
                fields: &["pinned", "sequence", "keys", "read", "refresh"],
            },
            Fields {
                name: "AuditDay",
                fields: &["peer", "day", "entries", "more"],
            },
            Fields {
                name: "Window",
                fields: &["start", "count", "refused", "held"],
            },
        ],
        kept: &["an `AuditDay`: `federation.keep_audit`, \"90d\", at most \"365d\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Decisions,
        records: &[Fields {
            name: "Decided",
            fields: &["key", "task", "subject", "answer", "at"],
        }],
        kept: &["`store.keep_decisions`, \"30d\""],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Pulls,
        records: &[
            Fields {
                name: "KeptPull",
                fields: &[
                    "key", "pull", "since", "read", "reviews", "checks", "closed",
                ],
            },
            Fields {
                name: "KeptCodeowners",
                fields: &["key", "form", "path", "etag", "at", "most", "file"],
            },
            Fields {
                name: "KeptBase",
                fields: &["key", "form", "at", "parts"],
            },
            Fields {
                name: "Reconciled",
                fields: &["repository", "repositories", "at", "validators"],
            },
        ],
        kept: &["`store.keep_pulls`, \"30d\" after a pull request closes"],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Recalls,
        records: &[Fields {
            name: "AdvisedReports",
            fields: &["reports"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Actions,
        records: &[
            Fields {
                name: "RerunRecord",
                fields: &["key", "operator", "credential", "at", "reruns", "outcome"],
            },
            Fields {
                name: "GestureRecord",
                fields: &[
                    "key",
                    "by",
                    "at",
                    "queue",
                    "seen",
                    "seen_at",
                    "hand_off",
                    "taken_out",
                    "own",
                ],
            },
            Fields {
                name: "LeftRecord",
                fields: &["key", "gesture", "left"],
            },
            Fields {
                name: "Offer",
                fields: &[
                    "id",
                    "verb",
                    "destination",
                    "workspace",
                    "channel",
                    "message",
                    "target",
                    "expires",
                    "confirm",
                    "snoozes",
                    "signing",
                    "handing",
                    "pressed",
                    "route",
                ],
            },
            Fields {
                name: "Snoozed",
                fields: &["key", "until", "by"],
            },
            Fields {
                name: "ChatMarks",
                fields: &["key", "pulls"],
            },
            Fields {
                name: "ApproveToken",
                fields: &["key", "sealed", "stored", "expires", "owner"],
            },
        ],
        kept: &[],
        encrypted: "an `ApproveToken`'s `sealed` and each sign-in an `Offer`'s `signing` holds, AES-256-GCM under a key HKDF-SHA256 derives from a secret",
        unencrypted: NOTHING,
        noted: NOTHING,
    },
    Record {
        held: Held::Activity,
        records: &[
            Fields {
                name: "ActivityDay",
                fields: &["day", "entries", "more", "refused"],
            },
            Fields {
                name: "Happened",
                fields: &["at", "run", "did"],
            },
            Fields {
                name: "OfRepository",
                fields: &["host", "repository"],
            },
            Fields {
                name: "OnPull",
                fields: &["host", "repository", "number", "head"],
            },
            Fields {
                name: "RefusedRequests",
                fields: &["to", "why", "count", "last"],
            },
        ],
        kept: &[
            "`store.keep_activity`, \"14d\", at most \"365d\"",
            "`store.activity.most` entries a day, 2000",
        ],
        encrypted: NOTHING,
        unencrypted: NOTHING,
        noted: "An event's entry names, in its `OfRepository`, the host and the full path of the repository it is of, or the package's name, where its source says, and a press's entry, in its `OnPull`, its pull request's repository, private repositories' too; they are kept as the rest of the day is, and the status page shows a viewer signed in at the forge only the entries of repositories they administer",
    },
    Record {
        held: Held::LinkKey,
        records: &[Fields {
            name: "LinkKey",
            fields: &["key"],
        }],
        kept: &[],
        encrypted: NOTHING,
        unencrypted: "`key`, what the status page's links are signed under: whoever reads the store can sign a link, and can already read everything the page shows; `herald status --new-key` replaces it",
        noted: NOTHING,
    },
];

#[cfg(test)]
mod tests;
