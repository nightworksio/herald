use std::borrow::Cow;

use herald_flows::{
    Cadence, Egress, Layer, Memory, Period, ROUND_SECRET, Rounds, Smtp, Tier, Upgrade, Wake,
};
use herald_kinds::Offer;
use herald_models::Speaks;
use std::num::NonZeroUsize;

use jiff::SignedDuration;

use crate::kinds::kinds;

/// A host herald runs on, as `herald doctor --layer` names it: what runs
/// there, the stores it offers, and how it is asked for rounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hosting {
    /// The CLI, on GitHub Actions or any other CI.
    Actions,
    /// A Cloudflare Worker.
    Worker,
    /// Deno, or Deno Deploy.
    Deno,
    /// A Vercel function.
    Vercel,
    /// A Netlify function.
    Netlify,
    /// `herald lambda`, as an AWS Lambda function.
    Lambda,
    /// `herald server` as an Azure Functions custom handler.
    Azure,
    /// A `wasi:http` component host with no database: `wasmtime serve`,
    /// wasmCloud and the like.
    Wasi,
    /// Spin, whose component host offers SQLite and Postgres.
    Spin,
    /// Fastly Compute.
    Fastly,
    /// Node or Bun, on a host of its own.
    Node,
    /// `herald server`, in a container or on any host.
    Server,
}

/// What herald runs as on a host (ADR-0017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Artefact {
    /// The native binary.
    Native,
    /// The wasm module, behind a JavaScript shim.
    Module,
    /// The `wasi:http` component.
    Component,
    /// The Fastly Compute service.
    Compute,
}

/// How often the deploy files ask for a poll where a platform's scheduler
/// asks for rounds.
pub const POLLED: SignedDuration = SignedDuration::from_mins(5);
/// How often the deploy files ask for housekeeping where a platform's
/// scheduler asks for rounds.
pub const HOUSEKEPT: SignedDuration = SignedDuration::from_hours(1);

/// How long Cloudflare Workers' `waitUntil` lets the work a request leaves
/// run after its answer:
/// <https://developers.cloudflare.com/workers/platform/limits/>.
const WORKER_AFTER: SignedDuration = SignedDuration::from_secs(30);

/// How long a Worker's Cron Trigger or a Durable Object's alarm runs:
/// <https://developers.cloudflare.com/workers/platform/limits/>.
const WORKER_ROUND: SignedDuration = SignedDuration::from_mins(15);

/// How long a Vercel function runs by default:
/// <https://vercel.com/docs/functions/limitations>.
const VERCEL_ROUND: SignedDuration = SignedDuration::from_secs(300);

/// How long a scheduled Netlify function runs:
/// <https://docs.netlify.com/build/functions/configuration/>.
const NETLIFY_ROUND: SignedDuration = SignedDuration::from_secs(30);

/// How long a Lambda function runs at most:
/// <https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html>.
const LAMBDA_ROUND: SignedDuration = SignedDuration::from_secs(900);

/// How many backend requests Fastly Compute lets a request make:
/// <https://docs.fastly.com/products/compute-resource-limits>.
const FASTLY_REQUESTS: NonZeroUsize = NonZeroUsize::new(32).unwrap();

/// The port 25 a provider blocks, as the page `source` says.
const fn blocks(source: &'static str) -> Smtp {
    Smtp::Blocks {
        ports: &[25],
        source,
    }
}

/// Where Cloudflare says a Worker's sockets reach no port 25.
const WORKER_PORTS: &str = "https://developers.cloudflare.com/workers/runtime-apis/tcp-sockets/";
/// Where AWS says it restricts email sent on port 25.
const LAMBDA_PORTS: &str =
    "https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/ec2-resource-limits.html";
/// Where Microsoft says Azure's platform services reach no port 25.
const AZURE_PORTS: &str = "https://learn.microsoft.com/en-us/troubleshoot/azure/virtual-network/troubleshoot-outbound-smtp-connectivity";
/// Where Vercel says its functions reach no port 25.
const VERCEL_PORTS: &str = "https://vercel.com/kb/guide/serverless-functions-and-smtp";

/// What is known of a Worker's `startTls()`: Cloudflare's page
/// <https://developers.cloudflare.com/workers/runtime-apis/tcp-sockets/>
/// does not say, and workerd's source shows only the open runtime.
const WORKER_UPGRADE: &str = "a Worker's startTls() runs in Cloudflare's network, whose code is not public and whose documentation does not say what it does with bytes the server sent before the upgrade that the Worker did not read; workerd, its open-source runtime, hands them to the TLS handshake, which refuses them";

/// What is known of `Deno.startTls()`: Deno's source alone shows it.
const DENO_UPGRADE: &str = "Deno's public source hands bytes the server sent before Deno.startTls(), which herald did not read, to the TLS handshake, which refuses them, and herald has not verified that Deno Deploy runs that same code";

/// What is known of an upgrade on Node or Bun: Node's source shows its
/// own; Bun's page
/// <https://bun.com/docs/runtime/nodejs-compat> marks its `node:tls`
/// partly implemented.
const BUN_UPGRADE: &str = "on Node the TLS socket takes over the connection's own handle, so bytes the server sent before the upgrade, which herald did not read, reach the TLS handshake, which refuses them; herald has not verified what Bun, whose node:tls its documentation marks partly implemented, does with them";

/// The secret Vercel's cron sends, which herald takes as the round secret
/// where that is unset.
pub const CRON_SECRET: &str = "CRON_SECRET";

/// The rounds a host's own scheduler asks for: a poll every `poll`, and
/// housekeeping every `housekeep`.
const fn platform(by: &'static str, poll: SignedDuration, housekeep: SignedDuration) -> Rounds {
    Rounds::Platform(Cadence {
        by: Cow::Borrowed(by),
        poll: Period::Every(poll),
        housekeep: Period::Every(housekeep),
    })
}

/// The rounds a host's own scheduler asks for at the shipped cadence.
const fn shipped(by: &'static str) -> Rounds {
    platform(by, POLLED, HOUSEKEPT)
}

impl Hosting {
    /// Every host, in ADR-0002's order: those with no endpoint, the
    /// serverless ones, and those that hold their endpoint open.
    pub const ALL: [Self; 12] = [
        Self::Actions,
        Self::Worker,
        Self::Deno,
        Self::Vercel,
        Self::Netlify,
        Self::Lambda,
        Self::Azure,
        Self::Wasi,
        Self::Spin,
        Self::Fastly,
        Self::Node,
        Self::Server,
    ];

    /// The host's name, as `herald doctor --layer` and its shim name it, and
    /// as runs on it take leases under.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Actions => "actions",
            Self::Worker => "worker",
            Self::Deno => "deno",
            Self::Vercel => "vercel",
            Self::Netlify => "netlify",
            Self::Lambda => "lambda",
            Self::Azure => "azure",
            Self::Wasi => "wasi",
            Self::Spin => "spin",
            Self::Fastly => "fastly",
            Self::Node => "node",
            Self::Server => "server",
        }
    }

    /// What the host is, as `herald doctor --help` names it.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Actions => "The CLI, on GitHub Actions or anywhere else",
            Self::Worker => "The wasm module on a Cloudflare Worker",
            Self::Deno => "The wasm module on Deno",
            Self::Vercel => "The wasm module as a Vercel function",
            Self::Netlify => "The wasm module as a Netlify function",
            Self::Lambda => "`herald lambda`, as an AWS Lambda function",
            Self::Azure => "`herald server` as an Azure Functions custom handler",
            Self::Wasi => "The WASI component on a `wasi:http` host",
            Self::Spin => "The WASI component on Spin",
            Self::Fastly => "herald on Fastly Compute",
            Self::Node => "The wasm module on Node or Bun",
            Self::Server => "`herald server`, in a container or on any host",
        }
    }

    /// The host named `name` that `artefact` runs on.
    ///
    /// # Errors
    ///
    /// Where `artefact` runs on no host of that name, naming those it runs
    /// on.
    pub fn running(name: &str, artefact: Artefact) -> Result<Self, String> {
        let ran = || {
            Self::ALL
                .into_iter()
                .filter(move |hosting| hosting.artefact() == artefact)
        };
        ran().find(|hosting| hosting.name() == name).ok_or_else(|| {
            let named: Vec<&str> = ran().map(Self::name).collect();
            format!(
                "{name} is no host herald knows; it runs on {}",
                named.join(", ")
            )
        })
    }

    /// What herald runs as there.
    #[must_use]
    pub const fn artefact(self) -> Artefact {
        match self {
            Self::Actions | Self::Lambda | Self::Azure | Self::Server => Artefact::Native,
            Self::Worker | Self::Deno | Self::Vercel | Self::Netlify | Self::Node => {
                Artefact::Module
            }
            Self::Wasi | Self::Spin => Artefact::Component,
            Self::Fastly => Artefact::Compute,
        }
    }

    /// What it offers beyond `Http`.
    #[must_use]
    pub const fn offered(self) -> &'static [Offer] {
        match self {
            Self::Actions => &[
                Offer::Sqlite,
                Offer::Postgres,
                Offer::D1,
                Offer::DurableObject,
                Offer::WorkflowCache,
                Offer::Streams,
            ],
            Self::Worker => &[Offer::D1, Offer::DurableObject, Offer::Streams],
            Self::Deno => &[Offer::DenoKv, Offer::Streams],
            Self::Vercel | Self::Netlify | Self::Lambda => &[Offer::Postgres, Offer::Streams],
            Self::Azure | Self::Server => &[Offer::Sqlite, Offer::Postgres, Offer::Streams],
            Self::Spin => &[Offer::Sqlite, Offer::Postgres],
            Self::Wasi => &[],
            Self::Fastly => &[Offer::FastlyKv],
            Self::Node => &[
                Offer::Sqlite,
                Offer::Postgres,
                Offer::DenoKv,
                Offer::Streams,
            ],
        }
    }

    /// Whether it sends email by SMTP, and the ports its provider says it
    /// blocks, read 2026-11-27 (ADR-0094): Spin and Fastly document no
    /// outbound TCP for what herald runs there, and a `wasi:http` world
    /// imports no sockets.
    #[must_use]
    pub const fn smtp(self) -> Smtp {
        match self {
            Self::Worker => blocks(WORKER_PORTS),
            Self::Lambda => blocks(LAMBDA_PORTS),
            Self::Azure => blocks(AZURE_PORTS),
            Self::Vercel => blocks(VERCEL_PORTS),
            Self::Deno | Self::Netlify => Smtp::Undocumented,
            Self::Actions | Self::Node | Self::Server => Smtp::Open,
            Self::Wasi | Self::Spin | Self::Fastly => Smtp::Unoffered,
        }
    }

    /// What is known of its upgrade of a connection to TLS in place: on a
    /// Worker, on Deno and on Bun, the platform's own, which herald has not
    /// verified everywhere it runs; elsewhere herald's own or Node's, which
    /// hand what herald did not read to the TLS handshake.
    #[must_use]
    pub const fn upgrade(self) -> Upgrade {
        match self {
            Self::Worker => Upgrade::Unknown(WORKER_UPGRADE),
            Self::Deno => Upgrade::Unknown(DENO_UPGRADE),
            Self::Node => Upgrade::Unknown(BUN_UPGRADE),
            Self::Actions
            | Self::Server
            | Self::Lambda
            | Self::Azure
            | Self::Vercel
            | Self::Netlify
            | Self::Wasi
            | Self::Spin
            | Self::Fastly => Upgrade::Known,
        }
    }

    /// Whether it offers what `offer` names: `Http` everywhere, and the rest
    /// where [`Hosting::offered`] holds it.
    #[must_use]
    pub fn offers(self, offer: Offer) -> bool {
        offer == Offer::Http || self.offered().contains(&offer)
    }

    /// Whether it reaches the database a Worker keeps records in through
    /// the Worker's store endpoint, as the CLI does, rather than through a
    /// binding of its own (ADR-0119).
    #[must_use]
    pub const fn fronted(self) -> bool {
        matches!(self, Self::Actions)
    }

    /// The store kinds it keeps records in: every kind whose needs it
    /// offers.
    #[must_use]
    pub fn stores(self) -> Vec<&'static str> {
        kinds().store_kinds_offered(|offer| self.offers(offer))
    }

    /// The models it runs beside herald, each asked through its binding
    /// (ADR-0059).
    #[must_use]
    pub fn runs(self) -> Vec<Speaks> {
        match self {
            Self::Worker => vec![Speaks::WorkersAi],
            Self::Spin => vec![Speaks::Spin],
            Self::Actions
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Wasi
            | Self::Fastly
            | Self::Node
            | Self::Server => Vec::new(),
        }
    }

    /// The layer of ADR-0002 it serves.
    #[must_use]
    pub const fn tier(self) -> Tier {
        match self {
            Self::Actions => Tier::Actions,
            Self::Node | Self::Server => Tier::Container,
            Self::Worker
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Wasi
            | Self::Spin
            | Self::Fastly => Tier::Serverless,
        }
    }

    /// Whether it serves herald's endpoint, where commands are posted.
    #[must_use]
    pub const fn endpoint(self) -> bool {
        !matches!(self, Self::Actions)
    }

    /// Whether it holds sessions open: `herald server` holds them, and on a
    /// Worker its Durable Object does (ADR-0017).
    #[must_use]
    pub const fn sessions(self) -> bool {
        matches!(self, Self::Worker | Self::Server)
    }

    /// Whether `herald server` runs there, which alone names each
    /// request's peer address (ADR-0099).
    #[must_use]
    pub const fn peers(self) -> bool {
        matches!(self, Self::Server | Self::Azure)
    }

    /// Whether herald takes merge queues' steps there: everywhere but on
    /// Fastly Compute, where herald has no timer to pause between reads of
    /// a head it updated (ADR-0087).
    #[must_use]
    pub const fn steps(self) -> bool {
        !matches!(self, Self::Fastly)
    }

    /// What wakes the steps of a merge queue with `applied_by = "server"`
    /// as a webhook arrives: the work it leaves, where a process or a
    /// function invoked again runs it; a Durable Object's alarm on a
    /// Worker, whose `waitUntil` runs 30 seconds; and else the host's
    /// rounds alone (ADR-0087).
    #[must_use]
    pub const fn wakes(self) -> Wake {
        match self {
            Self::Server | Self::Azure | Self::Node => Wake::Work,
            Self::Lambda => Wake::Invoked,
            Self::Worker => Wake::Alarm,
            Self::Actions
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Wasi
            | Self::Spin
            | Self::Fastly => Wake::Rounds,
        }
    }

    /// How long a round, or the alarm or invocation a webhook's merge steps
    /// run in, may run there, where the platform's documentation bounds it,
    /// as `deploy/README.md` cites each.
    #[must_use]
    pub const fn lasts(self) -> Option<SignedDuration> {
        match self {
            Self::Worker => Some(WORKER_ROUND),
            Self::Vercel => Some(VERCEL_ROUND),
            Self::Netlify => Some(NETLIFY_ROUND),
            Self::Lambda => Some(LAMBDA_ROUND),
            Self::Actions
            | Self::Deno
            | Self::Azure
            | Self::Wasi
            | Self::Spin
            | Self::Fastly
            | Self::Node
            | Self::Server => None,
        }
    }

    /// How it reaches what herald fetches on others' behalf (ADR-0017).
    #[must_use]
    pub const fn egress(self) -> Egress {
        match self {
            Self::Wasi | Self::Spin | Self::Fastly => Egress::Unchecked,
            Self::Actions
            | Self::Worker
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Node
            | Self::Server => Egress::Checked,
        }
    }

    /// What asks it for rounds, as its deploy files ship.
    #[must_use]
    pub const fn rounds(self) -> Rounds {
        match self {
            Self::Actions => Rounds::Workflow,
            Self::Worker => shipped("the cron triggers in deploy/worker/wrangler.toml"),
            Self::Deno => shipped("Deno.cron in deploy/deno/main.ts"),
            Self::Vercel => shipped("Vercel cron, as deploy/vercel/vercel.json sets it,"),
            Self::Netlify => shipped("the scheduled functions in deploy/netlify/functions"),
            Self::Lambda => platform(
                "the Rounds schedule in deploy/lambda/template.yaml",
                POLLED,
                POLLED,
            ),
            Self::Azure => shipped("the poll and housekeep timer triggers in deploy/azure"),
            Self::Node | Self::Server => Rounds::Scheduled,
            Self::Wasi | Self::Spin | Self::Fastly => Rounds::Asked,
        }
    }

    /// The secrets, any one of which a request asking it for a round holds,
    /// where its rounds are asked for over HTTP alone.
    #[must_use]
    pub const fn round_secrets(self) -> &'static [&'static str] {
        match self {
            Self::Vercel => &[ROUND_SECRET, CRON_SECRET],
            Self::Wasi | Self::Spin | Self::Fastly => &[ROUND_SECRET],
            Self::Actions
            | Self::Worker
            | Self::Deno
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Node
            | Self::Server => &[],
        }
    }

    /// How long what it holds in memory lasts.
    #[must_use]
    pub const fn keyring(self) -> Memory {
        match self {
            Self::Azure | Self::Node | Self::Server => Memory::Lasting,
            Self::Actions
            | Self::Worker
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Wasi
            | Self::Spin
            | Self::Fastly => Memory::PerRequest,
        }
    }

    /// How long the work a request leaves may run after its answer, where
    /// the platform bounds it.
    #[must_use]
    pub const fn after(self) -> Option<SignedDuration> {
        match self {
            Self::Worker => Some(WORKER_AFTER),
            Self::Actions
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Wasi
            | Self::Spin
            | Self::Fastly
            | Self::Node
            | Self::Server => None,
        }
    }

    /// How many outbound requests a request and the work it leaves may
    /// make, where the platform bounds them.
    #[must_use]
    pub const fn requests(self) -> Option<NonZeroUsize> {
        match self {
            Self::Fastly => Some(FASTLY_REQUESTS),
            Self::Actions
            | Self::Worker
            | Self::Deno
            | Self::Vercel
            | Self::Netlify
            | Self::Lambda
            | Self::Azure
            | Self::Wasi
            | Self::Spin
            | Self::Fastly
            | Self::Node
            | Self::Server => None,
        }
    }

    /// What the host serves.
    #[must_use]
    pub fn layer(self) -> Layer {
        Layer {
            name: self.name(),
            tier: self.tier(),
            stores: self.stores(),
            runs: self.runs(),
            endpoint: self.endpoint(),
            sessions: self.sessions(),
            egress: self.egress(),
            rounds: self.rounds(),
            round_secrets: self.round_secrets(),
            keyring: self.keyring(),
            peers: self.peers(),
            steps: self.steps(),
            wakes: self.wakes(),
            smtp: self.smtp(),
            upgrade: self.upgrade(),
        }
    }

    /// Every host's layer, in ADR-0002's order.
    #[must_use]
    pub fn layers() -> Vec<Layer> {
        Self::ALL.into_iter().map(Self::layer).collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;

    const HTTP: [&str; 6] = [
        "dynamodb",
        "git-branch",
        "forgejo-branch",
        "gitlab-branch",
        "markers",
        "repo-variables",
    ];

    fn with(offered: &[&'static str]) -> Vec<&'static str> {
        offered.iter().copied().chain(HTTP).collect()
    }

    #[test]
    fn a_host_sends_by_smtp_where_it_offers_streams_and_names_the_port_its_provider_blocks() {
        let named = |kept: fn(Hosting) -> bool| -> Vec<&str> {
            Hosting::ALL
                .into_iter()
                .filter(|hosting| kept(*hosting))
                .map(Hosting::name)
                .collect()
        };
        assert_eq!(
            named(|hosting| hosting.offers(Offer::Streams) == (hosting.smtp() == Smtp::Unoffered)),
            [] as [&str; 0]
        );
        assert_eq!(
            named(|hosting| hosting.smtp() == Smtp::Unoffered),
            ["wasi", "spin", "fastly"]
        );
        assert_eq!(
            named(|hosting| matches!(
                hosting.smtp(),
                Smtp::Blocks { ports: [25], source } if source.starts_with("https://")
            )),
            ["worker", "vercel", "lambda", "azure"]
        );
        assert_eq!(
            named(|hosting| hosting.smtp() == Smtp::Undocumented),
            ["deno", "netlify"]
        );
        assert_eq!(Hosting::Server.layer().smtp, Smtp::Open);
    }

    #[test]
    fn a_host_whose_platform_upgrades_in_place_unseen_says_what_is_not_known() {
        let unknown: Vec<(&str, &str)> = Hosting::ALL
            .into_iter()
            .filter_map(|hosting| match hosting.layer().upgrade {
                Upgrade::Unknown(why) => Some((hosting.name(), why)),
                Upgrade::Known => None,
            })
            .collect();
        assert_eq!(
            unknown,
            [
                ("worker", WORKER_UPGRADE),
                ("deno", DENO_UPGRADE),
                ("node", BUN_UPGRADE)
            ]
        );
        for (_, why) in unknown {
            assert!(why.contains("TLS handshake, which refuses them"), "{why}");
        }
    }

    #[test]
    fn only_a_worker_and_spin_run_models_beside_herald() {
        for hosting in Hosting::ALL {
            let runs = match hosting {
                Hosting::Worker => vec![Speaks::WorkersAi],
                Hosting::Spin => vec![Speaks::Spin],
                _ => Vec::new(),
            };
            assert_eq!(hosting.runs(), runs, "{}", hosting.name());
        }
    }

    #[test]
    fn each_host_is_found_by_its_name_and_serves_what_it_describes() {
        for hosting in Hosting::ALL {
            assert_eq!(
                Hosting::running(hosting.name(), hosting.artefact()),
                Ok(hosting)
            );
            assert!(hosting.offers(Offer::Http));
            assert_eq!(hosting.endpoint(), hosting != Hosting::Actions);
            assert_eq!(
                hosting.layer(),
                Layer {
                    name: hosting.name(),
                    tier: hosting.tier(),
                    stores: hosting.stores(),
                    runs: hosting.runs(),
                    endpoint: hosting.endpoint(),
                    sessions: hosting.sessions(),
                    egress: hosting.egress(),
                    rounds: hosting.rounds(),
                    round_secrets: hosting.round_secrets(),
                    keyring: hosting.keyring(),
                    peers: hosting.peers(),
                    steps: hosting.steps(),
                    wakes: hosting.wakes(),
                    smtp: hosting.smtp(),
                    upgrade: hosting.upgrade(),
                }
            );
        }
        assert_eq!(Hosting::layers(), Hosting::ALL.map(Hosting::layer).to_vec());
        assert_eq!(
            Hosting::running("cloud", Artefact::Native),
            Err(
                "cloud is no host herald knows; it runs on actions, lambda, azure, server"
                    .to_owned()
            )
        );
        let sessions: Vec<Hosting> = Hosting::ALL
            .into_iter()
            .filter(|hosting| hosting.sessions())
            .collect();
        assert_eq!(sessions, [Hosting::Worker, Hosting::Server]);
        let peers: Vec<Hosting> = Hosting::ALL
            .into_iter()
            .filter(|hosting| hosting.peers())
            .collect();
        assert_eq!(peers, [Hosting::Azure, Hosting::Server]);
        let unstepped: Vec<Hosting> = Hosting::ALL
            .into_iter()
            .filter(|hosting| !hosting.steps())
            .collect();
        assert_eq!(unstepped, [Hosting::Fastly]);
    }

    #[test]
    fn a_webhook_wakes_a_queue_s_steps_through_each_host_s_own_deferral() {
        let woken = |wake: Wake| -> Vec<&str> {
            Hosting::ALL
                .into_iter()
                .filter(|hosting| hosting.wakes() == wake)
                .map(Hosting::name)
                .collect()
        };
        assert_eq!(woken(Wake::Work), ["azure", "node", "server"]);
        assert_eq!(woken(Wake::Invoked), ["lambda"]);
        assert_eq!(woken(Wake::Alarm), ["worker"]);
        assert_eq!(
            woken(Wake::Rounds),
            [
                "actions", "deno", "vercel", "netlify", "wasi", "spin", "fastly"
            ]
        );
    }

    #[test]
    fn a_round_lasts_as_long_as_each_platform_lets_it_run() {
        let lasts: Vec<(&str, Option<i64>)> = Hosting::ALL
            .into_iter()
            .map(|hosting| (hosting.name(), hosting.lasts().map(|lasts| lasts.as_secs())))
            .collect();
        assert_eq!(
            lasts,
            [
                ("actions", None),
                ("worker", Some(900)),
                ("deno", None),
                ("vercel", Some(300)),
                ("netlify", Some(30)),
                ("lambda", Some(900)),
                ("azure", None),
                ("wasi", None),
                ("spin", None),
                ("fastly", None),
                ("node", None),
                ("server", None),
            ]
        );
    }

    #[test]
    fn only_workers_bound_the_time_after_an_answer_and_only_fastly_the_requests() {
        for hosting in Hosting::ALL {
            assert_eq!(
                hosting.after(),
                (hosting == Hosting::Worker).then_some(SignedDuration::from_secs(30))
            );
            assert_eq!(
                hosting.requests().map(NonZeroUsize::get),
                (hosting == Hosting::Fastly).then_some(32)
            );
        }
    }

    #[test]
    fn each_host_is_described_as_doctor_s_help_names_it() {
        let described: Vec<&str> = Hosting::ALL.map(Hosting::description).to_vec();
        assert_eq!(
            described,
            [
                "The CLI, on GitHub Actions or anywhere else",
                "The wasm module on a Cloudflare Worker",
                "The wasm module on Deno",
                "The wasm module as a Vercel function",
                "The wasm module as a Netlify function",
                "`herald lambda`, as an AWS Lambda function",
                "`herald server` as an Azure Functions custom handler",
                "The WASI component on a `wasi:http` host",
                "The WASI component on Spin",
                "herald on Fastly Compute",
                "The wasm module on Node or Bun",
                "`herald server`, in a container or on any host",
            ]
        );
    }

    #[test]
    fn an_artefact_runs_only_on_its_own_hosts() {
        assert_eq!(
            Hosting::running("server", Artefact::Module),
            Err(
                "server is no host herald knows; it runs on worker, deno, vercel, netlify, node"
                    .to_owned()
            )
        );
        assert_eq!(
            Hosting::running("worker", Artefact::Component),
            Err("worker is no host herald knows; it runs on wasi, spin".to_owned())
        );
        assert_eq!(
            Hosting::running("spin", Artefact::Compute),
            Err("spin is no host herald knows; it runs on fastly".to_owned())
        );
        assert_eq!(
            Hosting::running("wasi", Artefact::Native),
            Err(
                "wasi is no host herald knows; it runs on actions, lambda, azure, server"
                    .to_owned()
            )
        );
    }

    #[test]
    fn each_host_keeps_records_in_every_store_whose_needs_it_offers() {
        let kept = [
            (
                Hosting::Actions,
                vec![
                    "sqlite",
                    "postgres",
                    "d1",
                    "durable-object",
                    "dynamodb",
                    "git-branch",
                    "forgejo-branch",
                    "gitlab-branch",
                    "markers",
                    "actions-cache",
                    "repo-variables",
                ],
            ),
            (Hosting::Worker, with(&["d1", "durable-object"])),
            (Hosting::Deno, with(&["deno-kv"])),
            (Hosting::Vercel, with(&["postgres"])),
            (Hosting::Netlify, with(&["postgres"])),
            (Hosting::Lambda, with(&["postgres"])),
            (Hosting::Azure, with(&["sqlite", "postgres"])),
            (Hosting::Wasi, with(&[])),
            (Hosting::Spin, with(&["sqlite", "postgres"])),
            (Hosting::Fastly, with(&["fastly-kv"])),
            (Hosting::Node, with(&["sqlite", "postgres", "deno-kv"])),
            (Hosting::Server, with(&["sqlite", "postgres"])),
        ];
        for (hosting, stores) in kept {
            assert_eq!(hosting.stores(), stores, "{}", hosting.name());
        }
        assert!(!Hosting::Server.offers(Offer::WorkflowCache));
        assert!(Hosting::Actions.offers(Offer::WorkflowCache));
        let fronted: Vec<Hosting> = Hosting::ALL
            .into_iter()
            .filter(|hosting| hosting.fronted())
            .collect();
        assert_eq!(fronted, [Hosting::Actions]);
    }

    #[test]
    fn each_host_names_its_layer_its_egress_and_what_asks_it_for_rounds() {
        let described = |hosting: Hosting| {
            (
                hosting.tier(),
                hosting.egress(),
                hosting.round_secrets(),
                hosting.keyring(),
            )
        };
        let unchecked = (
            Tier::Serverless,
            Egress::Unchecked,
            &[ROUND_SECRET][..],
            Memory::PerRequest,
        );
        for hosting in [Hosting::Wasi, Hosting::Spin, Hosting::Fastly] {
            assert_eq!(described(hosting), unchecked);
            assert_eq!(hosting.rounds(), Rounds::Asked);
        }
        let served = (
            Tier::Serverless,
            Egress::Checked,
            &[][..],
            Memory::PerRequest,
        );
        for hosting in [
            Hosting::Worker,
            Hosting::Deno,
            Hosting::Netlify,
            Hosting::Lambda,
        ] {
            assert_eq!(described(hosting), served);
        }
        assert_eq!(
            described(Hosting::Vercel),
            (
                Tier::Serverless,
                Egress::Checked,
                &[ROUND_SECRET, CRON_SECRET][..],
                Memory::PerRequest
            )
        );
        assert_eq!(
            described(Hosting::Azure),
            (Tier::Serverless, Egress::Checked, &[][..], Memory::Lasting)
        );
        let held = (Tier::Container, Egress::Checked, &[][..], Memory::Lasting);
        for hosting in [Hosting::Node, Hosting::Server] {
            assert_eq!(described(hosting), held);
            assert_eq!(hosting.rounds(), Rounds::Scheduled);
        }
        assert_eq!(
            described(Hosting::Actions),
            (Tier::Actions, Egress::Checked, &[][..], Memory::PerRequest)
        );
        assert_eq!(Hosting::Actions.rounds(), Rounds::Workflow);
        assert_eq!(
            Hosting::Lambda.rounds(),
            Rounds::Platform(Cadence {
                by: Cow::Borrowed("the Rounds schedule in deploy/lambda/template.yaml"),
                poll: Period::Every(POLLED),
                housekeep: Period::Every(POLLED),
            })
        );
        assert_eq!(POLLED, SignedDuration::from_mins(5));
        assert_eq!(HOUSEKEPT, SignedDuration::from_hours(1));
    }

    #[test]
    fn each_platform_s_deploy_files_ask_for_rounds_as_its_host_says() {
        let shipped: [(Hosting, &str, &[&str]); 5] = [
            (
                Hosting::Worker,
                "deploy/worker/wrangler.toml",
                &[include_str!("../../../deploy/worker/wrangler.toml")],
            ),
            (
                Hosting::Deno,
                "deploy/deno/main.ts",
                &[include_str!("../../../deploy/deno/main.ts")],
            ),
            (
                Hosting::Vercel,
                "deploy/vercel/vercel.json",
                &[include_str!("../../../deploy/vercel/vercel.json")],
            ),
            (
                Hosting::Netlify,
                "deploy/netlify/functions",
                &[
                    include_str!("../../../deploy/netlify/functions/poll.mjs"),
                    include_str!("../../../deploy/netlify/functions/housekeep.mjs"),
                ],
            ),
            (
                Hosting::Azure,
                "deploy/azure",
                &[
                    include_str!("../../../deploy/azure/poll/function.json"),
                    include_str!("../../../deploy/azure/housekeep/function.json"),
                ],
            ),
        ];
        for (hosting, path, files) in shipped {
            let asked = matches!(
                hosting.rounds(),
                Rounds::Platform(cadence) if cadence.by.contains(path)
                    && (&cadence.poll, &cadence.housekeep)
                        == (&Period::Every(POLLED), &Period::Every(HOUSEKEPT))
            );
            assert!(asked, "{}", hosting.name());
            let text = files.concat();
            assert!(text.contains("*/5 * * * *\""), "{path}");
            assert!(
                text.contains(" 17 * * * *\"") || text.contains("\"17 * * * *\""),
                "{path}"
            );
        }
    }

    #[test]
    fn the_deploy_readme_lists_the_stores_each_host_keeps_records_in() {
        let readme = include_str!("../../../deploy/README.md");
        let shims = [
            (Hosting::Worker, "`worker/`"),
            (Hosting::Deno, "`deno/`"),
            (Hosting::Node, "`node/`"),
            (Hosting::Vercel, "`vercel/`"),
            (Hosting::Netlify, "`netlify/`"),
            (Hosting::Lambda, "`lambda/`"),
            (Hosting::Azure, "`azure/`"),
            (Hosting::Wasi, "`component/`"),
            (Hosting::Spin, "`spin/`"),
            (Hosting::Fastly, "`fastly/`"),
            (Hosting::Server, "`compose/`, `kubernetes/`, `helm/herald/`"),
        ];
        for (hosting, shim) in shims {
            let row: Vec<&str> = readme
                .lines()
                .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
                .find(|cells| cells.get(2) == Some(&shim))
                .unwrap_or_default();
            let listed: Vec<String> = hosting
                .stores()
                .iter()
                .map(|store| format!("`{store}`"))
                .collect();
            assert_eq!(
                row.get(3).copied(),
                Some(listed.join(", ").as_str()),
                "{shim}"
            );
        }
    }
}
