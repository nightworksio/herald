//! Each rule whose window began and was not yet watched: its view's open
//! pull requests read, a nudge announced for each that waited past one of
//! its stages, once a stage and spell of waiting, unless a press snoozed
//! it (ADR-0056, ADR-0098), a plan to
//! re-run each flaky check failing on them (ADR-0065), and an alert on
//! each that left the merge queue for a reason it names (ADR-0078), and
//! alerts on its view's release, each audience of its routes judged as its
//! board tells it (ADR-0085).

use herald_config::{Config, Rule};
use herald_core::{
    Address, Pull, SnoozeKey, SourceName, dequeue_event, dequeues, grouped, nudge_event, nudges,
};
use herald_ports::{Actions, Store};
use lunarlight_clock::Clock;
use lunarlight_crypto::Signer;
use lunarlight_http::Http;
use lunarlight_rand::Random;

use crate::announce::{Ports, Stop, announce};
use crate::deciding::decided_rows;
use crate::poll::{Fresh, Sweep};
use crate::prepare::Connected;
use crate::report::{Reads, due, settled, view_pulls};

/// The rule `name`, where its window began and was not yet watched: a
/// nudge of each row of its view that reached a stage, the longest
/// waiting first, up to its `most`, then an alert on each that left the
/// merge queue for a reason it names, the latest first, up to its `most`,
/// each seen as its repository is, then its alerts on its view's release.
pub(crate) async fn nudged<S: Store, C: Clock, G: Signer + Random, H: Http>(
    flow: (&Config, &Connected<H>, &Ports<'_, S, C, G>),
    (name, rule): (&str, &Rule),
    run: &str,
    reads: &mut Reads,
) -> Option<Sweep> {
    let (config, connected, ports) = flow;
    let start = rule.watch.schedule.window(ports.clock.now())?;
    let (identity, record) = match due(ports, name, start).await {
        Ok(due) => due?,
        Err(stop) => return Some(Sweep::Stopped(stop)),
    };
    let view = config.views.get(&rule.watch.view)?;
    let read = match view_pulls(flow, (&rule.watch.view, view, None), reads).await {
        Ok(read) => read,
        Err(stop) => return Some(Sweep::Stopped(stop)),
    };
    let decided = decided_rows(flow, view, &read.pulls).await.rows;
    let shown = grouped(&view.view, decided.clone(), herald_core::Beside::default());
    let source = SourceName::new(name);
    let mut announced = Vec::new();
    let mut awake = Vec::new();
    for nudge in rule
        .stages
        .as_ref()
        .map(|stages| nudges(&shown, stages, rule.most))
        .unwrap_or_default()
    {
        if !snoozed(ports, name, &nudge.row.pull).await {
            awake.push(nudge);
        }
    }
    let nudged = awake.into_iter().map(|nudge| nudge_event(name, nudge));
    let dequeued = dequeues(&shown, &rule.dequeued, rule.most)
        .into_iter()
        .map(|dequeue| dequeue_event(name, dequeue));
    for event in nudged.chain(dequeued) {
        let event = match event {
            Ok(event) => event,
            Err(problem) => return Some(Sweep::Stopped(Stop::Source(problem.to_string()))),
        };
        let reached = announce(config, connected, ports, &source, &event, run).await;
        announced.push(Fresh {
            event,
            announced: reached,
            held: None,
        });
    }
    let watched = (view, &read, decided.as_slice());
    let further = async {
        if rule.rerun {
            announced
                .extend(crate::reruns::planned(flow, (name, rule), (view, &shown), run).await?);
        }
        let (alerts, verdicts) =
            crate::readying::alerted(flow, (name, rule), watched, (record.as_ref(), run)).await?;
        announced.extend(alerts);
        Ok::<_, Stop>(verdicts)
    };
    let verdicts = match further.await {
        Ok(verdicts) => verdicts,
        Err(stop) => return Some(Sweep::Stopped(stop)),
    };
    let window = identity.clone();
    let cursor = settled(
        ports,
        (name, identity),
        record.as_ref(),
        (&announced, verdicts),
    )
    .await;
    Some(Sweep::Reported {
        window,
        pulls: read.pulls.len(),
        shown: decided.len(),
        announced,
        cursor,
    })
}

/// Whether a press snoozed the rule `rule`'s nudges of `pull` until after
/// now; a snooze that cannot be read snoozes nothing (ADR-0098).
async fn snoozed<S: Store, C: Clock, G>(
    ports: &Ports<'_, S, C, G>,
    rule: &str,
    pull: &Pull,
) -> bool {
    let Some(actions) = ports.store.actions() else {
        return false;
    };
    let key = SnoozeKey {
        rule: rule.to_owned(),
        host: Address::parse(&pull.url)
            .map(|page| page.authority())
            .unwrap_or_default(),
        repository: pull.repository.clone(),
        number: pull.number,
    };
    matches!(
        actions.snoozed(&key).await,
        Ok(Some(kept)) if kept.value.until > ports.clock.now()
    )
}
