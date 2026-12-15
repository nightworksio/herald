//! What the repository's Actions settings say of the actions the GitHub
//! workflow a first run writes names (ADR-0117), and each request of a
//! source its job's own token cannot make (ADR-0100).

use herald_compose::GITHUB_TOKEN;
use herald_config::Granted;
use herald_core::Address;
use herald_sources_forge::Forge;
use lunarlight_secret::Secret;

use super::workflow::{Ci, checkout};
use super::{Ran, Trying};
use crate::actions_policy::{Run, herald_action, judged, unknown};

/// What the Actions settings of `repository` on `forge`, at `api` or the
/// forge's own, say of the actions the GitHub workflow `ran` names, read
/// with the token in `trying`'s `GITHUB_TOKEN`: a line each (ADR-0117).
/// The token goes to GitHub's own API, a GHE.com tenant's, or an `api` the
/// operator `vouched` for by `--api` or by answering its question; any
/// other `api` is left unread. Then a line for each request of a source
/// that no entry `granted` holds can let the job's own token make.
pub(super) async fn allowed(
    (forge, api, repository): (Forge, Option<&str>, &str),
    (ran, vouched, granted): (&Ran, bool, &Granted),
    trying: &Trying<'_>,
) -> Vec<String> {
    let Ran::Workflow {
        ci: Ci::Actions,
        commit,
        ..
    } = ran
    else {
        return Vec::new();
    };
    let token =
        crate::var(trying.vars, GITHUB_TOKEN).map(|token| Secret::named(GITHUB_TOKEN, token));
    let (action, pin) = checkout().split_once('@').unwrap_or_default();
    let runs = [
        Run {
            action: herald_action(),
            reference: Some(commit.as_str()),
        },
        Run {
            action,
            reference: pin.split_whitespace().next(),
        },
    ];
    let findings = match api {
        None => {
            judged(
                trying.connect,
                (&forge.api_at(forge.public_host()), repository),
                token,
                &runs,
            )
            .await
        }
        Some(api)
            if vouched
                || Address::parse(api)
                    .is_some_and(|address| Forge::at(address.host()) == Some(Forge::GitHub)) =>
        {
            judged(trying.connect, (api, repository), token, &runs).await
        }
        Some(api) => unknown(
            repository,
            &runs,
            &format!(
                "{GITHUB_TOKEN} goes to {api} only where --api names it; give --api to read them"
            ),
        ),
    };
    findings
        .notes
        .into_iter()
        .chain(findings.mistakes)
        .chain(crate::permissions::beyond(granted))
        .collect()
}
