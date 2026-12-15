//! What one route an event reaches does with it (ADR-0045, ADR-0048,
//! ADR-0096).

use herald_config::Config;
use herald_core::{Event, HeldEvent, SourceName};
use herald_ports::Store;
use lunarlight_clock::Clock;
use lunarlight_crypto::Signer;
use lunarlight_http::Http;
use lunarlight_rand::Random;

use super::{Asked, Outcome, Run, Within, stopped};
use crate::grouping::Grouped;

/// What the route `running` announces on did with `event`, from `source`
/// within `within`: withdrawn where the forge withdrew it, held where the
/// route's quiet hours hold it (ADR-0096), gathered where the route groups
/// (ADR-0045), and announced otherwise.
pub(super) async fn announced_on<S: Store, C: Clock, G: Signer + Random, H: Http>(
    running: &Run<'_, S, C, G, H>,
    config: &Config,
    (source, within): (&SourceName, Within<'_>),
    event: &Event,
) -> Outcome {
    if event.withdrawn() {
        let id = &running.route.config.route.id;
        if let Some(outcome) = crate::quieting::withdrawn(running.ports.store, id, event).await {
            return outcome;
        }
        let released = (event.identity(), Some(event.project()));
        let held = HeldEvent {
            source: source.clone(),
            member: None,
            event: event.clone(),
        };
        return Box::pin(running.withdraw(config, released, Some(held), Asked::Forge)).await;
    }
    let event = &match running.reissued(event).await {
        Ok(event) => event,
        Err(reason) => return stopped(reason),
    };
    let quiet = running.route.config.route.delivery.quiet.as_ref();
    if let Some(quiet) = quiet.filter(|_| !within.released)
        && let Some(outcome) = crate::quieting::held(
            running,
            (
                quiet,
                config.store.most_record(),
                config.announce.latest_attempts,
            ),
            (source, within.member),
            event,
        )
        .await
    {
        return outcome;
    }
    match &running.route.config.route.delivery.group {
        Some(grouping) => {
            Grouped {
                run: running,
                config,
                grouping,
            }
            .announce(source, event)
            .await
        }
        None => running.announce(event, &config.templates).await,
    }
}
