//! Forge webhooks: each verified with its source's secret and admitted once
//! before it is read, and the release it publishes left to announce, or the
//! source whose tag it made left to poll (ADR-0007, ADR-0013, ADR-0032).

use std::collections::BTreeMap;

use herald_core::{SourceName, status};
use herald_kinds::{Hooked, Source};
use herald_ports::Store;
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_secret::Secret;
use lunarlight_webhook::Scheme;

use super::jobs::{Job, Member};
use super::replies::{Answered, missing, refused, text_reply, unread};
use super::{Inbound, Serving};
use crate::merging::served;
use crate::verification::{Checking, Posting, Verified, admitted, verified};

/// The secret each forge source's webhooks are signed with, by the source,
/// and each GitHub App's, by the App (ADR-0041).
#[derive(Debug, Clone, Default)]
pub struct Webhooks {
    pub(crate) sources: BTreeMap<SourceName, Secret<String>>,
    pub(crate) apps: BTreeMap<String, Secret<String>>,
}

/// What a delivery whose release is left to announce is answered.
const ANNOUNCES: &str = "herald announces the release";
/// What a delivery whose tag is left to a poll is answered.
const POLLS: &str = "herald polls the source for the tag";
/// What a delivery saying the owner's repositories changed is answered.
const RELISTS: &str = "herald lists the owner's repositories again";
/// What an App's delivery left to several sources is answered.
const FANS: &str = "herald takes the delivery for each source the App reaches";
/// What an App's delivery no source takes is answered.
const UNTAKEN: &str = "no source the App reaches takes the delivery";
/// What a delivery whose change kept mode folds is answered (ADR-0061).
const FOLDS: &str = "herald keeps the pull request's change";
/// What a delivery that wakes merge queues herald server steps is answered
/// (ADR-0087).
const STEPS: &str = "herald reads the source's merge queues and takes the steps due";

/// The answer to a delivery whose work is left to `job`, saying `what`
/// herald does.
fn accepted(job: Job, what: &str) -> Answered {
    Answered {
        reply: text_reply(status::ACCEPTED, what).reply,
        refused: None,
        job: Some(job),
    }
}

/// The delivery `inbound`, sent to `to` and signed under `scheme` with
/// `secret`, verified and admitted once, or the answer refusing it.
async fn checked<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (to, scheme, secret): (&str, Scheme<'static>, &Secret<String>),
    inbound: &Inbound<'_>,
) -> Result<Verified, Box<Answered>> {
    let store = serving.ports.store;
    let now = serving.ports.clock.now();
    let checked = match verified(
        serving.verifier,
        Posting {
            to,
            scheme,
            key: secret.expose(),
        },
        inbound.headers,
        inbound.body,
        Checking {
            now,
            bounds: &serving.config.server.inbound,
        },
    )
    .await
    {
        Ok(verified) => admitted(store, serving.admission, scheme.name(), &verified, now)
            .await
            .map(|()| verified),
        Err(rejected) => Err(rejected),
    };
    match checked {
        Ok(verified) => Ok(verified),
        Err(rejected) => Err(Box::new(refused(serving, to, &rejected).await)),
    }
}

/// The work `hooked` leaves for the source `source`, of a delivery
/// verified as `verified` under `scheme`, and what herald says it does;
/// none where it leaves nothing, and why.
fn job_of(
    source: SourceName,
    hooked: Hooked,
    (scheme, verified): (Scheme<'static>, Verified),
) -> Result<(Job, &'static str), &'static str> {
    let polled = |relist| Job::Poll {
        source: source.clone(),
        scheme,
        verified: verified.clone(),
        relist,
    };
    match hooked {
        Hooked::Event(event) => Ok((
            Job::Announce {
                source,
                event,
                member: None,
                scheme,
                verified,
            },
            ANNOUNCES,
        )),
        Hooked::Member {
            event,
            id,
            visibility,
        } => Ok((
            Job::Announce {
                source,
                event,
                member: Some(Member { id, visibility }),
                scheme,
                verified,
            },
            ANNOUNCES,
        )),
        Hooked::Poll => Ok((polled(false), POLLS)),
        Hooked::Relist => Ok((polled(true), RELISTS)),
        Hooked::Nothing(why) => Err(why),
    }
}

/// The fold of the change a delivery with `inbound`'s headers and body
/// makes to the pull requests of `source`, read by `hooking`, where a view
/// reads the source kept (ADR-0061).
///
/// # Errors
///
/// Why the delivery could not be read.
fn fold_of<S: Store, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    (source, hooking): (&SourceName, &Source),
    inbound: &Inbound<'_>,
    (scheme, verified): (Scheme<'static>, &Verified),
) -> Result<Option<Job>, String> {
    if !crate::kept::folds((serving.config, serving.ports.store), source) {
        return Ok(None);
    }
    Ok(hooking
        .folded(inbound.headers, inbound.body)?
        .map(|folding| Job::Fold {
            source: source.clone(),
            folding,
            scheme,
            verified: verified.clone(),
        }))
}

/// The wake of the merge queues of `source` whose steps this run takes, of
/// a delivery verified as `verified` under `scheme`, where it takes any.
fn step_of<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    source: &SourceName,
    (scheme, verified): (Scheme<'static>, &Verified),
) -> Option<Job> {
    let steps = serving.merging.is_some() && !served(serving.config, Some(source)).is_empty();
    steps.then(|| Job::Step {
        source: source.clone(),
        scheme,
        verified: verified.clone(),
    })
}

/// The work a delivery leaves beside what its source makes of it: `fold`
/// and `step`, where each is some, with what herald says each does.
fn beside(fold: Option<Job>, step: Option<Job>) -> Vec<(Job, &'static str)> {
    let folded = fold.map(|fold| (fold, FOLDS));
    folded
        .into_iter()
        .chain(step.map(|step| (step, STEPS)))
        .collect()
}

/// `found`, the work a delivery leaves, with `more` beside it, each with
/// what herald says it does: one job alone, or every one fanned; why it
/// does nothing where it leaves no work at all.
fn with_more(
    found: Result<(Job, &'static str), &'static str>,
    more: impl IntoIterator<Item = (Job, &'static str)>,
    (scheme, verified): (Scheme<'static>, &Verified),
) -> Result<(Job, &'static str), &'static str> {
    let (mut jobs, why) = match found {
        Ok(job) => (vec![job], None),
        Err(why) => (Vec::new(), Some(why)),
    };
    jobs.extend(more);
    let Some(&(_, what)) = jobs.first() else {
        return Err(why.unwrap_or_default());
    };
    if jobs.len() == 1 {
        return jobs.pop().ok_or(what);
    }
    Ok((
        Job::Fanned {
            jobs: jobs.into_iter().map(|(job, _)| job).collect(),
            scheme,
            verified: verified.clone(),
        },
        what,
    ))
}

/// A webhook of the source `name`, verified and admitted, and the release
/// it publishes left to announce.
pub(super) async fn hooked<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    name: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    let source = SourceName::new(name);
    let Some((hooking, scheme, secret)) = serving
        .config
        .sources
        .get(&source)
        .zip(serving.webhooks.sources.get(&source))
        .and_then(|(hooking, secret)| hooking.scheme().map(|scheme| (hooking, scheme, secret)))
    else {
        return missing("webhook of such a source");
    };
    let to = format!("sources.{name}");
    let verified = match checked(serving, (&to, scheme, secret), inbound).await {
        Ok(verified) => verified,
        Err(refused) => return *refused,
    };
    let fold = fold_of(serving, (&source, hooking), inbound, (scheme, &verified));
    match (hooking.hooked(inbound.headers, inbound.body), fold) {
        (Ok(hooked), Ok(fold)) => {
            let more = beside(fold, step_of(serving, &source, (scheme, &verified)));
            let found = job_of(source, hooked, (scheme, verified.clone()));
            match with_more(found, more, (scheme, &verified)) {
                Ok((job, what)) => accepted(job, what),
                Err(why) => text_reply(status::OK, why),
            }
        }
        (Err(error), _) | (_, Err(error)) => {
            unread(serving.ports.store, scheme.name(), &verified, error).await
        }
    }
}

/// A webhook of the GitHub App `name`, verified and admitted, and left to
/// each source reading as the App that takes it: an owner source whose
/// owner holds its repository, or the source of that repository
/// (ADR-0041).
pub(super) async fn app_hooked<S: Store, C: Clock, G, V: Verifier, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    name: &str,
    inbound: &Inbound<'_>,
) -> Answered {
    let reading: Vec<(&SourceName, &herald_kinds::Source)> = serving
        .config
        .sources
        .iter()
        .filter(|(_, source)| {
            source
                .installed()
                .is_some_and(|installed| installed.app == name)
        })
        .collect();
    let Some((scheme, secret)) = serving
        .webhooks
        .apps
        .get(name)
        .zip(reading.iter().find_map(|(_, source)| source.scheme()))
        .map(|(secret, scheme)| (scheme, secret))
    else {
        return missing("webhook of such an App");
    };
    let to = format!("github_apps.{name}");
    let verified = match checked(serving, (&to, scheme, secret), inbound).await {
        Ok(verified) => verified,
        Err(refused) => return *refused,
    };
    let mut jobs: Vec<(Job, &str)> = reading
        .into_iter()
        .filter_map(|(source, hooking)| {
            let hooked = hooking.hooked(inbound.headers, inbound.body).ok()?;
            let fold = fold_of(serving, (source, hooking), inbound, (scheme, &verified))
                .unwrap_or_default();
            let more = beside(fold, step_of(serving, source, (scheme, &verified)));
            let found = job_of(source.clone(), hooked, (scheme, verified.clone()));
            with_more(found, more, (scheme, &verified)).ok()
        })
        .collect();
    match jobs.len() {
        0 => text_reply(status::OK, UNTAKEN),
        1 => {
            let (job, what) = jobs.remove(0);
            accepted(job, what)
        }
        _ => accepted(
            Job::Fanned {
                jobs: jobs.into_iter().map(|(job, _)| job).collect(),
                scheme,
                verified,
            },
            FANS,
        ),
    }
}
