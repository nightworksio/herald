//! The repository a webhook delivery is of, as an owner source's filters
//! read it (ADR-0030).

use std::collections::BTreeMap;

use herald_core::{Delivered, Origin, Visibility};
use herald_wire::SourceError;
use serde::Deserialize;

use crate::Forge;
use crate::owner::{Property, flagged, levelled, named, properties};
use crate::wire::read;

/// A repository, as GitHub's and Forgejo's deliveries describe it.
#[derive(Deserialize)]
struct Described {
    id: u64,
    name: String,
    full_name: String,
    topics: Option<Vec<String>>,
    custom_properties: Option<BTreeMap<String, Option<Property>>>,
    visibility: Option<String>,
    private: Option<bool>,
    internal: Option<bool>,
    archived: Option<bool>,
    fork: Option<bool>,
    is_template: Option<bool>,
    template: Option<bool>,
    language: Option<String>,
}

/// A GitHub or Forgejo delivery, by the repository it is of.
#[derive(Deserialize)]
struct Repositoried {
    repository: Described,
}

/// A Forgejo run's delivery, by the repository its run is of.
#[derive(Deserialize)]
struct Ran {
    run: Repositoried,
}

/// A project, as GitLab's release hook describes it.
#[derive(Deserialize)]
struct Project {
    id: u64,
    path_with_namespace: String,
    visibility_level: Option<u8>,
}

/// A GitLab delivery, by the project it is of.
#[derive(Deserialize)]
struct Projected {
    project: Project,
}

/// Where the events of the repository `delivered`, of the id `id`, on
/// `forge` at `host` come from: private where the forge does not say who
/// may see it.
pub(crate) fn origin(forge: Forge, host: &str, (id, delivered): (String, Delivered)) -> Origin {
    let owner = delivered
        .path
        .rsplit_once('/')
        .map_or_else(String::new, |(owner, _)| owner.to_owned());
    Origin {
        forge: forge.kind().to_owned(),
        host: host.to_owned(),
        owner,
        repository: delivered.path,
        id,
        topics: delivered.topics.unwrap_or_default(),
        properties: delivered.properties.unwrap_or_default(),
        visibility: delivered.visibility.unwrap_or(Visibility::Private),
        areas: None,
        source: None,
    }
}

/// The last name of the full path `path`.
fn last(path: &str) -> String {
    path.rsplit('/').next().unwrap_or_default().to_owned()
}

/// A GitHub or Forgejo repository, by its id and what it names of itself.
fn github(described: Described) -> (String, Delivered) {
    let visibility = described.visibility.as_deref().map(named).or_else(|| {
        described
            .private
            .map(|private| flagged(Some(private), described.internal))
    });
    (
        described.id.to_string(),
        Delivered {
            name: described.name,
            path: described.full_name,
            topics: described.topics,
            properties: described.custom_properties.map(properties),
            visibility,
            archived: described.archived,
            fork: described.fork,
            template: described.is_template.or(described.template),
            language: described.language,
        },
    )
}

/// The forge's id of the repository the delivery `payload` is of, and
/// the repository as the delivery describes it.
pub(crate) fn delivered(
    forge: Forge,
    what: &'static str,
    payload: &[u8],
) -> Result<(String, Delivered), SourceError> {
    Ok(match forge {
        Forge::GitHub | Forge::Forgejo => github(read::<Repositoried>(what, payload)?.repository),
        Forge::GitLab => {
            let project = read::<Projected>(what, payload)?.project;
            let name = last(&project.path_with_namespace);
            (
                project.id.to_string(),
                Delivered {
                    name,
                    visibility: project.visibility_level.map(|level| levelled(Some(level))),
                    path: project.path_with_namespace,
                    ..Delivered::default()
                },
            )
        }
    })
}

/// The forge's id of the repository the run delivery `payload` is of, and
/// the repository as the delivery describes it: Forgejo names it in its
/// run.
pub(crate) fn delivered_run(
    forge: Forge,
    what: &'static str,
    payload: &[u8],
) -> Result<(String, Delivered), SourceError> {
    match forge {
        Forge::Forgejo => Ok(github(read::<Ran>(what, payload)?.run.repository)),
        Forge::GitHub | Forge::GitLab => delivered(forge, what, payload),
    }
}

#[cfg(test)]
mod tests;
