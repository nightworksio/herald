//! What a forge source's polled events become: of the project a template
//! names, or of an origin.

use herald_core::Polled;
use herald_kinds::Unpolled;

/// The name of the repository at `path`, without its owner.
pub(crate) fn named(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `polled` with each event announced as of the project a template named,
/// where one did, or why it named none.
pub(crate) fn projected(
    polled: Polled,
    project: Option<Result<String, String>>,
) -> Result<Polled, Unpolled> {
    match project {
        None => Ok(polled),
        Some(Err(reason)) => Err(Unpolled::Unreadable(reason)),
        Some(Ok(project)) => Ok(Polled {
            events: polled
                .events
                .into_iter()
                .map(|event| event.of_project(&project))
                .collect::<Result<_, _>>()
                .map_err(Unpolled::unreadable)?,
            ..polled
        }),
    }
}

/// `polled`, each of its events from `origin`.
pub(crate) fn originated(polled: Polled, origin: &herald_core::Origin) -> Polled {
    Polled {
        events: polled
            .events
            .into_iter()
            .map(|event| event.from_origin(origin.clone()))
            .collect(),
        ..polled
    }
}
