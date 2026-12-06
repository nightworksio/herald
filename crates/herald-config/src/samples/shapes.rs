use herald_core::{
    ACTION, ACTOR, ATTEMPT, AUTHOR, Attribute, BASE, BOT, BRANCH, COMMIT, CONCLUSION, CREATOR,
    DRAFT, DUE, ENVIRONMENT, FROM, HEAD, ID, ISSUES_CLOSED, ISSUES_OPEN, Kind, LABELS, MERGED_BY,
    MILESTONE_LINK, NUMBER, PATH, PRODUCTION, REF, REPOSITORY, RULE, SEVERITY, STATE, STATE_REASON,
    TASK, TIER, TOOL, TRIGGER, VIEW, WORKFLOW,
};

use super::{SAMPLE_AUTHOR, SAMPLE_BRANCH, SAMPLE_PULL, SAMPLE_REPOSITORY};

/// A value a shipped kind's sample gives one of its attributes.
#[derive(Debug, Clone, Copy)]
pub(super) enum Given {
    /// A text.
    Text(&'static str),
    /// A number.
    Number(u64),
    /// A flag.
    Flag(bool),
}

impl Given {
    /// The attribute it is.
    pub(super) fn attribute(self) -> Attribute {
        match self {
            Self::Text(text) => Attribute::Text(text.to_owned()),
            Self::Number(number) => Attribute::Number(number.into()),
            Self::Flag(flag) => Attribute::Flag(flag),
        }
    }
}

/// How a sample of a kind herald ships reads: its title and body, and the
/// attributes it gives a value of their own, each as its source or rule
/// writes them.
#[derive(Debug)]
pub(super) struct Shape {
    /// The kind.
    pub(super) kind: &'static Kind,
    /// Its title.
    pub(super) title: &'static str,
    /// Its body, empty where its source or rule writes none.
    pub(super) body: &'static str,
    /// The attributes it gives a value of their own.
    pub(super) given: &'static [(&'static str, Given)],
}

/// The title of a version's sample.
const VERSION_TITLE: &str = "Sample project 1.2.0";
/// The release notes of a version's sample.
const NOTES: &str = "## Added\n\n- a sample change";
/// The commit a sample's run and pull request are on.
const SAMPLE_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
/// The environment a sample's deployment is to, and its tier.
const SAMPLE_ENVIRONMENT: &str = "production";
/// What a rule's sample says of its pull request.
const PULLED: &[(&str, Given)] = &[
    (REPOSITORY, Given::Text(SAMPLE_REPOSITORY)),
    (NUMBER, Given::Number(1)),
    (AUTHOR, Given::Text(SAMPLE_AUTHOR)),
    (BOT, Given::Flag(false)),
];

/// The shape of each kind herald ships a sample of, but a report, which a
/// sample view shows.
const SHAPES: &[Shape] = &[
    Shape {
        kind: &Kind::RELEASE,
        title: VERSION_TITLE,
        body: NOTES,
        given: &[],
    },
    Shape {
        kind: &Kind::PACKAGE_VERSION,
        title: VERSION_TITLE,
        body: NOTES,
        given: &[],
    },
    Shape {
        kind: &Kind::FEED_ENTRY,
        title: "A sample entry",
        body: "The sample entry's text.",
        given: &[],
    },
    Shape {
        kind: &Kind::MESSAGE,
        title: "A sample message",
        body: "What the sample app says.",
        given: &[],
    },
    Shape {
        kind: &Kind::RUN,
        title: "CI failed on main",
        body: SAMPLE_PULL,
        given: &[
            (ACTION, Given::Text("completed")),
            (CONCLUSION, Given::Text("failure")),
            (WORKFLOW, Given::Text("CI")),
            (TRIGGER, Given::Text("push")),
            (BRANCH, Given::Text(SAMPLE_BRANCH)),
            (COMMIT, Given::Text(SAMPLE_COMMIT)),
            (NUMBER, Given::Number(42)),
            (ATTEMPT, Given::Number(1)),
            (ACTOR, Given::Text(SAMPLE_AUTHOR)),
            (FROM, Given::Text("actions")),
        ],
    },
    Shape {
        kind: &Kind::ALERT,
        title: "Code scanning alert #1 opened: A sample finding",
        body: "",
        given: &[
            (ACTION, Given::Text("created")),
            (TOOL, Given::Text("code-scanning")),
            (SEVERITY, Given::Text("high")),
            (RULE, Given::Text("sample-rule")),
            (PATH, Given::Text("src/sample.rs")),
            (NUMBER, Given::Number(1)),
        ],
    },
    Shape {
        kind: &Kind::PULL_REQUEST,
        title: "Pull request #1 merged: Add a sample",
        body: "",
        given: &[
            (ACTION, Given::Text("merged")),
            (NUMBER, Given::Number(1)),
            (AUTHOR, Given::Text(SAMPLE_AUTHOR)),
            (BOT, Given::Flag(false)),
            (BASE, Given::Text(SAMPLE_BRANCH)),
            (HEAD, Given::Text("add-a-sample")),
            (COMMIT, Given::Text(SAMPLE_COMMIT)),
            (DRAFT, Given::Flag(false)),
            (MERGED_BY, Given::Text("sample-maintainer")),
            (LABELS, Given::Text("enhancement")),
        ],
    },
    Shape {
        kind: &Kind::ISSUE,
        title: "Issue #3 closed: A sample issue",
        body: "",
        given: &[
            (ACTION, Given::Text("closed")),
            (NUMBER, Given::Number(3)),
            (AUTHOR, Given::Text(SAMPLE_AUTHOR)),
            (BOT, Given::Flag(false)),
            (STATE_REASON, Given::Text("completed")),
            (LABELS, Given::Text("bug")),
        ],
    },
    Shape {
        kind: &Kind::MILESTONE,
        title: "Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01",
        body: "The sample milestone's description.",
        given: &[
            (ACTION, Given::Text("closed")),
            (NUMBER, Given::Number(1)),
            (MILESTONE_LINK, Given::Text("v1.2.0")),
            (DUE, Given::Text("2026-12-01")),
            (ISSUES_OPEN, Given::Number(0)),
            (ISSUES_CLOSED, Given::Number(3)),
        ],
    },
    Shape {
        kind: &Kind::DEPLOYMENT,
        title: "Deployment of v1.2.0 to production succeeded",
        body: "Deployment finished successfully.",
        given: &[
            (ENVIRONMENT, Given::Text(SAMPLE_ENVIRONMENT)),
            (STATE, Given::Text("success")),
            (PRODUCTION, Given::Flag(true)),
            (TIER, Given::Text(SAMPLE_ENVIRONMENT)),
            (REF, Given::Text("v1.2.0")),
            (COMMIT, Given::Text(SAMPLE_COMMIT)),
            (TASK, Given::Text("deploy")),
            (CREATOR, Given::Text(SAMPLE_AUTHOR)),
            (ID, Given::Number(1)),
        ],
    },
    Shape {
        kind: &Kind::NUDGE,
        title: SAMPLE_PULL,
        body: "",
        given: PULLED,
    },
    Shape {
        kind: &Kind::RERUN,
        title: SAMPLE_PULL,
        body: "",
        given: PULLED,
    },
    Shape {
        kind: &Kind::DEQUEUED,
        title: SAMPLE_PULL,
        body: "",
        given: PULLED,
    },
    Shape {
        kind: &Kind::READINESS,
        title: "queue",
        body: "",
        given: &[(VIEW, Given::Text("queue"))],
    },
];

/// The shape of a sample of `kind`, where herald ships the kind.
pub(super) fn shape(kind: &Kind) -> Option<&'static Shape> {
    SHAPES.iter().find(|shape| shape.kind == kind)
}
