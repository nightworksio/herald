//! What doctor says of each merge queue (ADR-0087): where it merges and
//! through whose queue, how, how a branch is brought up to date, its write
//! credential, where its steps are taken, what becomes of a pull request
//! it handed over once its gesture's maker lost the role, why one does not
//! start, and, online, what its forge says of its branch and the methods
//! its repository allows.

use herald_config::{Config, MergeQueue};
use herald_core::Duration;
use herald_core::merging::{AppliedBy, RoleLost, Runs, Updated, Vouches};
use herald_kinds::{Branched, Merging, Writers, WritingApp};
use herald_ports::DynHttp;

use super::{Findings, Gap, Layer, Period, Rounds, Wake, gap, listed};
use crate::prepare::{MergeReading, PreparedSource, Signing};
use crate::{Applier, ROUND_SECRET};

/// What the forge of each merge queue says of the queue's branch and
/// repository, asked through each source's `Http`: whether it has a merge
/// queue or merge train there that herald can hand a pull request to, by
/// which method, whether it lets a pull request merge there only through
/// it, and whether the repository allows the queue's method.
pub(super) async fn forge_said(
    sources: &[(&PreparedSource, &dyn DynHttp)],
    running: Option<&Workflow>,
) -> Findings {
    let mut findings = Findings::default();
    let readings = sources
        .iter()
        .flat_map(|(source, http)| source.merging.iter().map(move |reading| (reading, *http)));
    for (reading, http) in readings {
        let name = reading.name.as_str();
        let what = format!("reading the merge queue \"{name}\"");
        let key = |key: &str| format!("merge_queues.{name}.{key}");
        let methods = if reading.method.is_some() {
            match reading.reader.methods(http).await {
                Ok(methods) => Some(methods),
                Err(error) => {
                    findings
                        .gaps
                        .push(gap(&what, key("method"), error.into_reason()));
                    None
                }
            }
        } else {
            None
        };
        if let Some(methods) = &methods {
            match crate::merging::allowed(reading.method, methods) {
                Ok(method) => findings.notes.push(format!(
                    "The merge queue {name}: the repository allows a merge by \"{}\".",
                    method.name()
                )),
                Err(why) => findings.gaps.push(gap(&what, key("method"), why)),
            }
        }
        if let Some(signing) = &reading.signing {
            let writers = reading.reader.writers(http, &reading.branch).await;
            findings
                .notes
                .push(others(name, (signing, running), &writers));
        }
        if reading.queueless {
            continue;
        }
        match reading.reader.branch(http, &reading.branch).await {
            Err(error) => findings.gaps.push(gap(
                &what,
                format!("merge_queues.{name}"),
                error.into_reason(),
            )),
            Ok(branched) => branch_said(reading, (&branched, methods.as_ref()), &mut findings),
        }
    }
    findings
}

/// The workflow file a run is from, as GitHub Actions names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    /// The base URL of its forge's API.
    api: String,
    /// Its repository's full path.
    repository: String,
    /// Its path in that repository.
    path: String,
}

impl Workflow {
    /// The workflow `named` names, as `GITHUB_WORKFLOW_REF` holds it,
    /// `owner/repo/<path>@<ref>`, in a repository of the forge whose API
    /// is at `api`, as `GITHUB_API_URL` names it; none where it names no
    /// path.
    #[must_use]
    pub fn running(api: &str, named: &str) -> Option<Self> {
        let (named, _) = named.split_once(REF)?;
        let mut parts = named.splitn(3, '/');
        let (owner, repository, path) = (parts.next()?, parts.next()?, parts.next()?);
        [owner, repository, path]
            .iter()
            .all(|part| !part.is_empty())
            .then(|| Self {
                api: api.trim_end_matches('/').to_owned(),
                repository: format!("{owner}/{repository}"),
                path: path.to_owned(),
            })
    }

    /// Whether it is the workflow file at `path` in the repository
    /// `signing` names.
    fn is(&self, signing: &Signing, path: &str) -> bool {
        self.path == path
            && self.repository.eq_ignore_ascii_case(&signing.repository)
            && self
                .api
                .eq_ignore_ascii_case(signing.api.trim_end_matches('/'))
    }
}

/// What separates a workflow's path from its ref in `GITHUB_WORKFLOW_REF`.
const REF: &str = "@refs/";

/// What doctor says of who besides herald may write the repository of the
/// merge queue `name`, whose updates a gesture vouches for by the forge's
/// signature, `signing` naming herald's own write credential and `running`
/// the workflow file doctor runs from, which it counts as herald's own.
pub(super) fn others(
    name: &str,
    (signing, running): (&Signing, Option<&Workflow>),
    writers: &Writers,
) -> String {
    let own = |app: &WritingApp| {
        signing.installation == Some(app.installation)
            || signing.app.as_deref().is_some_and(|issuer| {
                issuer.parse::<u64>() == Ok(app.id) || app.client_id.as_deref() == Some(issuer)
            })
    };
    let mut named: Vec<String> = writers
        .workflows
        .iter()
        .filter(|path| !running.is_some_and(|running| running.is(signing, path)))
        .map(|path| format!("the workflow {path}"))
        .collect();
    named.extend(writers.apps.iter().filter(|app| !own(app)).map(|app| {
        if app.every {
            format!("the App {}", app.name)
        } else {
            format!(
                "the App {} where it is installed on this repository",
                app.name
            )
        }
    }));
    let named: Vec<&str> = named.iter().map(String::as_str).collect();
    let unread = writers.unread.join("; ");
    let said = match (named.is_empty(), unread.is_empty()) {
        (true, true) => "no workflow's token and no App but herald's own may write the repository's contents, so it vouches for herald's own update alone".to_owned(),
        (true, false) => format!(
            "herald found no other writer of the repository's contents, but could not tell them all, so it may vouch for more than herald's own update: {unread}"
        ),
        (false, true) => format!(
            "{} may write the repository's contents, so it vouches for such a commit any of them makes as for herald's own update; where one may, give updated = \"never\" or \"approved\"",
            listed(&named, "and")
        ),
        (false, false) => format!(
            "{} may write the repository's contents, so it vouches for such a commit any of them makes as for herald's own update; where one may, give updated = \"never\" or \"approved\". herald could not tell every other writer: {unread}",
            listed(&named, "and")
        ),
    };
    format!(
        "The merge queue {name}: updated = \"signed\" lets a gesture vouch for a commit the forge signed whose parents are the head it vouched for and the base's head, as herald's own update is; {said}."
    )
}

/// What doctor says of `branched`, the branch of the merge queue `reading`
/// reads, in a repository allowing `methods` where they were read.
fn branch_said(
    reading: &MergeReading,
    (branched, methods): (&Branched, Option<&herald_kinds::Methods>),
    findings: &mut Findings,
) {
    let (name, branch) = (reading.name.as_str(), reading.branch.as_str());
    let what = format!("reading the merge queue \"{name}\"");
    let asked = (reading.runs, reading.method, reading.forge);
    let unhanded = crate::merging::unhanded(asked, branched, methods);
    let handed = unhanded.is_empty();
    for (key, why) in unhanded {
        findings
            .gaps
            .push(gap(&what, format!("merge_queues.{name}.{key}"), why));
    }
    if !handed || reading.runs == Runs::Herald {
        return;
    }
    findings.notes.push(match (branched.queue, branched.queued.method) {
        (Some(true), Some(method)) => format!(
            "The merge queue {name}: the forge has a merge queue or merge train on {branch}, merging by \"{}\".",
            method.name()
        ),
        (Some(true), None) => format!(
            "The merge queue {name}: the forge has a merge queue or merge train on {branch}."
        ),
        _ => format!(
            "The merge queue {name}: the forge would not say whether {branch} has a merge queue or merge train, as on a branch under classic protection; each pull request is handed to it all the same."
        ),
    });
}

/// What `queue`, named `name`, does, as doctor says it.
fn said(name: &str, queue: &MergeQueue) -> String {
    let runs = match queue.runs {
        Runs::Forge => "through the forge's merge queue",
        Runs::Herald => "through herald's own queue",
    };
    let method = queue.method.map_or_else(
        || "no method".to_owned(),
        |method| format!("method {}", method.name()),
    );
    let write = queue.writing().map_or_else(
        || "no write credential".to_owned(),
        |write| format!("the write credential {}, held apart", write.name()),
    );
    let applied = match queue.applied_by {
        AppliedBy::Command => "its steps taken by `herald merge-queue --apply`",
        AppliedBy::Server => {
            "its steps taken by the host serving herald's endpoint, which then reads its write credential"
        }
        AppliedBy::Rounds => {
            "its steps taken by merge rounds, on whichever host runs them, which then reads its write credential"
        }
    };
    let role_lost = match (queue.runs, queue.role_lost) {
        (Runs::Forge, RoleLost::TakeOut) => {
            ", a pull request it handed over taken out of the forge's queue once its gesture's maker no longer holds its least role"
        }
        (Runs::Forge, RoleLost::Stay) => {
            ", a pull request it handed over left in the forge's queue once its gesture's maker no longer holds its least role"
        }
        (Runs::Herald, _) => "",
    };
    let vouches = match queue.vouches {
        Vouches::Gesture => "the head at the gesture's time on the forge",
        Vouches::Seen => "the head herald first reads with the gesture",
        Vouches::Approved => {
            "the head herald first reads with the gesture, once one holding its least role approved it"
        }
    };
    format!(
        "The merge queue {name} merges into {} of {} on {} {runs}, with {method}, a gesture vouching for {vouches}, a push stamped up to {} before it counted as after it, a branch brought up to date by {}, {write}, {applied}{role_lost}. It reads with its source's read credential: {}.",
        queue.branch,
        queue.forge.repository,
        queue.forge.forge,
        Duration(queue.skew).written(),
        queue.forge.update.name(),
        queue.forge.reads
    )
}

/// Why `updated = "signed"` on `forge` with `signer` can never let a
/// gesture vouch for the head herald's own update made, where it cannot:
/// no forge but GitHub signs a commit it makes, and off github.com only a
/// `signer` names whose signature counts.
#[must_use]
pub fn unsigned(forge: &Merging, signer: Option<&str>) -> Option<&'static str> {
    if !MergeQueue::signs(forge.forge) {
        return Some(UNSIGNED_FORGE);
    }
    (!MergeQueue::proves_signed(forge, signer)).then_some(UNSIGNED_HOST)
}

/// Why `updated = "signed"` on herald's own queue `queue` can never let a
/// gesture vouch for the head herald's own update made, where it cannot.
fn unsigned_queue(queue: &MergeQueue) -> Option<&'static str> {
    if queue.runs != Runs::Herald || queue.updated != Updated::Signed {
        return None;
    }
    unsigned(&queue.forge, queue.signer.as_deref())
}

/// Why `updated = "signed"` never carries on GitLab or Forgejo.
const UNSIGNED_FORGE: &str = "updated = \"signed\" never lets a gesture vouch for the head herald's own update made here: GitLab's rebase rewrites the commits, and Forgejo's API cannot tell the instance's signature from an author's, so every update needs a new gesture; give updated = \"approved\" to let an approval of the updated head vouch for it, or updated = \"never\" to say so";

/// Why `updated = "signed"` never carries off github.com without a signer.
const UNSIGNED_HOST: &str = "updated = \"signed\" never lets a gesture vouch for the head herald's own update made here: off github.com herald knows no committer the instance signs its own commits for; give signer = the committer its web flow signs for, which you vouch is the instance's own and no user's, or updated = \"approved\" or \"never\"";

/// What takes the steps of each merge queue of `config` on `layer`, of
/// `layers`, said as a note, and a gap for each whose steps no run there
/// takes (ADR-0087).
pub(super) fn stepped_on(
    config: &Config,
    (layer, layers): (&Layer, &[Layer]),
    findings: &mut Findings,
) {
    for (name, queue) in &config.merge_queues {
        let by = queue.applied_by;
        if by == AppliedBy::Command {
            continue;
        }
        if !takes(layer, by) {
            let stepping: Vec<&str> = layers
                .iter()
                .filter(|layer| takes(layer, by))
                .map(|layer| layer.name)
                .collect();
            findings.gaps.push(gap(
                &format!("the merge queue \"{name}\""),
                format!("merge_queues.{name}.applied_by"),
                unstepped(by, layer, &stepping),
            ));
            continue;
        }
        let woken = if by == AppliedBy::Server {
            woken(layer.wakes)
        } else {
            ""
        };
        findings.notes.push(format!(
            "The merge queue {name} on the {} layer: its steps are taken in each merge round, {}{woken}.",
            layer.name,
            merged(&layer.rounds)
        ));
    }
}

/// Whether a run on `layer` takes the steps of a queue applied by `by`:
/// a merge round where herald takes steps there, and the host serving
/// herald's endpoint where it serves one.
fn takes(layer: &Layer, by: AppliedBy) -> bool {
    let round = Applier::Round {
        serving: layer.endpoint,
    };
    layer.steps && round.takes(by)
}

/// What asks a layer whose rounds `rounds` names for a merge round.
fn merged(rounds: &Rounds) -> String {
    match rounds {
        Rounds::Workflow => "by herald merge in a scheduled workflow".to_owned(),
        Rounds::Scheduled => "after each poll at [schedule] poll".to_owned(),
        Rounds::Platform(cadence) => match cadence.poll {
            Period::Every(_) => {
                format!("after each poll {} asks for, {}", cadence.by, cadence.poll)
            }
            Period::As(_) | Period::Never => format!(
                "after each poll {} asks for, which polls {}",
                cadence.by, cadence.poll
            ),
        },
        Rounds::Asked => format!(
            "as POST /herald/round/poll or /herald/round/merge asks for one, carrying {ROUND_SECRET}"
        ),
    }
}

/// What wakes a queue's steps as a webhook arrives on a layer woken by
/// `wake`, as the note on its steps ends.
const fn woken(wake: Wake) -> &'static str {
    match wake {
        Wake::Work => {
            ", and as each webhook of its source wakes it, in the work the webhook leaves"
        }
        Wake::Invoked => {
            ", and as each webhook of its source wakes it, in the event invocation the function hands itself"
        }
        Wake::Alarm => {
            ", and as each webhook of its source wakes it, in a Durable Object's alarm, which runs one at a time"
        }
        Wake::Rounds => ", and no webhook wakes it there",
    }
}

/// Why no run on `layer` takes the steps of a queue applied by `by`,
/// naming the layers in `stepping` that do.
fn unstepped(by: AppliedBy, layer: &Layer, stepping: &[&str]) -> String {
    let run = if stepping.is_empty() {
        String::new()
    } else {
        format!("run herald on the {} layer, or ", listed(stepping, "or"))
    };
    let why = if layer.steps {
        format!(
            "leaves its steps to the host serving herald's endpoint, and the {} layer serves none",
            layer.name
        )
    } else {
        format!(
            "leaves its steps to {}, and herald on the {} layer has no timer to pause between reads of a head it updated",
            if by == AppliedBy::Server {
                "the host serving herald's endpoint"
            } else {
                "merge rounds"
            },
            layer.name
        )
    };
    format!(
        "applied_by = \"{}\" {why}, so no step is ever taken here; {run}give applied_by = \"command\" and run herald merge-queue --apply on a schedule",
        by.name()
    )
}

/// Each merge queue of `config` said, and a gap for each reason one does
/// not start.
pub(super) fn queued(config: &Config, findings: &mut Findings) {
    let markers = config.store.reads_posts();
    for (name, queue) in &config.merge_queues {
        findings.notes.push(said(name, queue));
        let at = |key: &str| format!("merge_queues.{name}.{key}");
        for (key, why) in crate::merging::unstarted(queue, markers) {
            let key = if key == "store" {
                "store.kind".to_owned()
            } else {
                at(key)
            };
            findings
                .gaps
                .push(gap(&format!("the merge queue \"{name}\""), key, why));
        }
        if let Some(why) = unsigned_queue(queue) {
            let feature = format!("the merge queue \"{name}\"");
            findings
                .gaps
                .push(gap(&feature, at("updated"), why.to_owned()));
        }
    }
}
