//! The layers of support and what each host offers (ADR-0002).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;

use herald_models::Speaks;
use jiff::SignedDuration;

/// A layer of support, in ADR-0002's order: each serves everything the one
/// before it serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// The CLI in a workflow or any CI, with no endpoint.
    Actions,
    /// A serverless driver's endpoint.
    Serverless,
    /// A process of its own that holds its endpoint open.
    Container,
}

impl Tier {
    /// The tier as ADR-0002 and doctor's JSON name it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Actions => "actions",
            Self::Serverless => "serverless",
            Self::Container => "container",
        }
    }
}

/// How a host reaches what herald fetches on others' behalf (ADR-0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Egress {
    /// Names resolve where a private address is refused.
    Checked,
    /// Names resolve out of herald's sight, so nothing is fetched on others'
    /// behalf until `HERALD_EGRESS_GUARDED` says the host's egress refuses
    /// private addresses.
    Unchecked,
}

/// How often a platform's own scheduler asks for each round, as its deploy
/// files ship or as the operator's own say (ADR-0116).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cadence {
    /// What asks, as a sentence names it.
    pub by: Cow<'static, str>,
    /// How often it asks for a poll.
    pub poll: Period,
    /// How often it asks for housekeeping.
    pub housekeep: Period,
}

/// How often a scheduler asks for one round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Period {
    /// Once every so long.
    Every(SignedDuration),
    /// As the cron expression says, which doctor reads no period from.
    As(String),
    /// Never.
    Never,
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Every(period) => write!(f, "every {period:#}"),
            Self::As(cron) => write!(f, "as \"{cron}\" says"),
            Self::Never => f.write_str("never"),
        }
    }
}

/// What asks a layer for its rounds of polling and housekeeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rounds {
    /// A scheduled workflow, running `herald poll` and `herald housekeep`.
    Workflow,
    /// herald itself, at the periods the config's `[schedule]` names.
    Scheduled,
    /// The platform's own scheduler.
    Platform(Cadence),
    /// Only a request holding the round secret.
    Asked,
}

/// What wakes, as a webhook of its source arrives, the steps of a merge
/// queue the host serving herald's endpoint takes (ADR-0087).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wake {
    /// The work the webhook leaves, which the process runs after its
    /// answer.
    Work,
    /// The work the webhook leaves, which the function hands to itself as
    /// an event invocation.
    Invoked,
    /// A Durable Object's alarm, which runs one at a time.
    Alarm,
    /// Nothing: the host's rounds alone step the queue.
    Rounds,
}

/// How long what a layer holds in memory lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    /// As long as the process, across requests.
    Lasting,
    /// One request, or one run.
    PerRequest,
}

/// Whether a layer sends email by SMTP, and the ports its provider says it
/// blocks (ADR-0094).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Smtp {
    /// It opens connections, and nothing herald reads says a port is
    /// blocked.
    Open,
    /// It opens connections, but to none of `ports`, as `source` says.
    Blocks {
        /// The ports it blocks.
        ports: &'static [u16],
        /// The page of its provider that says so.
        source: &'static str,
    },
    /// It opens connections, and its provider documents no port rule.
    Undocumented,
    /// It opens no TCP connection.
    Unoffered,
}

/// What is known of a layer's upgrade of a connection to TLS in place
/// (ADR-0094): whether bytes a server sent before it, which herald did not
/// read, can reach the session after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upgrade {
    /// None can: herald's own code, or its platform's public source, hands
    /// them to the TLS handshake, which refuses them.
    Known,
    /// What its platform does with them is not known, as this says.
    Unknown(&'static str),
}

/// What a layer of support serves (ADR-0002), as its host describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Layer {
    /// Its name, as `herald doctor --layer` writes it.
    pub name: &'static str,
    /// The layer of ADR-0002 it belongs to.
    pub tier: Tier,
    /// The store kinds it keeps records in.
    pub stores: Vec<&'static str>,
    /// The models it runs beside herald, each asked through its binding
    /// (ADR-0059).
    pub runs: Vec<Speaks>,
    /// Whether it serves herald's endpoint, where commands are posted.
    pub endpoint: bool,
    /// Whether it holds sessions open, which carry commands to it.
    pub sessions: bool,
    /// How it reaches what herald fetches on others' behalf.
    pub egress: Egress,
    /// What asks it for rounds.
    pub rounds: Rounds,
    /// The secrets, any one of which a request asking it for a round holds,
    /// where its rounds are asked for over HTTP alone.
    pub round_secrets: &'static [&'static str],
    /// How long the keys it keeps in memory last.
    pub keyring: Memory,
    /// Whether `herald server` runs there, which alone names each
    /// request's peer address (ADR-0099).
    pub peers: bool,
    /// Whether herald takes merge queues' steps there, pausing between
    /// reads of a head it updated: those of a queue with `applied_by =
    /// "rounds"` in its merge rounds, and, where it serves herald's
    /// endpoint, of one with `"server"` (ADR-0087).
    pub steps: bool,
    /// What wakes the steps of a merge queue with `applied_by = "server"`
    /// as a webhook arrives there.
    pub wakes: Wake,
    /// Whether it sends email by SMTP (ADR-0094).
    pub smtp: Smtp,
    /// What is known of its upgrade of a connection to TLS in place
    /// (ADR-0094).
    pub upgrade: Upgrade,
}

/// What doctor finds set where it runs, for the settings a layer needs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Here {
    /// Whether the config is held to what is set here, as `--online` asks:
    /// a setting a layer needs and that is unset here is a gap rather than a
    /// note.
    pub online: bool,
    /// Whether `HERALD_EGRESS_GUARDED` is `true` here.
    pub guarded: bool,
    /// The round secrets set here.
    pub round_secrets: BTreeSet<String>,
    /// Whether this build asks models, as its `models` feature says
    /// (ADR-0057).
    pub models: bool,
    /// The Worker's own `wrangler.toml`, where doctor read one (ADR-0116).
    pub wrangler: Option<crate::Wrangler>,
}
