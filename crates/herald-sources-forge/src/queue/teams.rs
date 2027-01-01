//! The teams of the organization or group owning a source's repositories,
//! read for a view's load where the source says `teams = "forge"`, each
//! with its members' logins, held for the round alone (ADR-0077).

use herald_core::{MOST_FORGE_TEAMS, MOST_TEAM_MEMBERS, Team, Teams};
use herald_kinds::{Teamed, Unpolled};
use lunarlight_forge::{Account, Flow, Limits, Listed, Membership};
use lunarlight_http::DynHttp;
use serde::Deserialize;

use crate::asked::{Unasked, allowed, polled};
use crate::forge::{OWNER, whole};
use crate::paging::page;
use crate::{Forge, Origin, Token};

/// What a forge's listing of teams is called in an error.
const TEAMS: &str = "team listing";

/// What a forge's listing of a team's members is called in an error.
const MEMBERS: &str = "team member listing";

/// The permission a token on `forge` needs to read its teams.
pub(crate) const fn permission(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => {
            "Members: read as a GitHub App or fine-grained token, or read:org as a classic token, on GitHub Enterprise Server and GHE.com too"
        }
        Forge::GitLab => {
            "read_api, as a member of the group who may see its members, on GitLab self-managed and Dedicated too"
        }
        Forge::Forgejo => {
            "read:organization, as a member of the organization who may see its teams, on Gitea too"
        }
    }
}

/// The most requests one read of the teams of an owner on `forge` takes:
/// the pages listing them, and the pages listing each one's members.
pub(crate) const fn cost(forge: Forge) -> usize {
    let page = page(forge);
    MOST_FORGE_TEAMS.div_ceil(page) + MOST_FORGE_TEAMS * MOST_TEAM_MEMBERS.div_ceil(page)
}

/// What doctor says of a source on `forge` reading its forge's teams, after
/// the source's name.
pub(crate) fn note(forge: Forge) -> String {
    let which = match forge {
        Forge::GitHub => {
            "its organization's teams, each named org/team as a review request names it"
        }
        Forge::GitLab => {
            "its group and each group under it, each named by its full path as a CODEOWNERS file names it, with its direct members"
        }
        Forge::Forgejo => "its organization's teams, each named org/team",
    };
    format!(
        "reads {which}, for each view showing its load, each round it is read: at most {MOST_FORGE_TEAMS} teams, each with at most {MOST_TEAM_MEMBERS} members, by at most {} requests, none conditional, since herald keeps no team. Their members' logins are held for the round alone, to tell which team a review request or a review counts for, and are never shown or kept; a team the config names keeps the config's members. A forge team's name and figures reach only a route that says private = true and herald queue with --private or [cli] private. Its token needs {}; a forge that refuses leaves the load to the config's teams, so an area only a forge team gives members to folds, and herald doctor --online names the permission; a forge whose rate limit is reached stops the view's read until the limit resets, never folding.",
        cost(forge),
        permission(forge)
    )
}

/// The owner of the repository at the full path `repository` on `forge`:
/// its organization or user, or its GitLab project's group or namespace.
pub(crate) fn owner_of(forge: Forge, repository: &str) -> &str {
    let split = match forge {
        Forge::GitLab => repository.rsplit_once('/'),
        Forge::GitHub | Forge::Forgejo => repository.split_once('/'),
    };
    split.map_or(repository, |(owner, _)| owner)
}

/// `host` without its port, as a pull request's page names its host.
fn portless(host: &str) -> &str {
    host.rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()))
        .map_or(host, |(named, _)| named)
}

/// A GitLab group under another, as its listing names it.
#[derive(Deserialize)]
struct Grouped {
    id: u64,
    full_path: String,
}

/// How a source reads: the API it asks under and its token.
type Reading<'a> = (&'a Origin, Option<&'a Token>);

/// The teams or the members `asked` lists of `what`; none where the forge
/// refuses it. A forge that cannot be reached is named by `what` alone,
/// never by the address asked, which names a team.
async fn read<F, T>(
    http: &(dyn DynHttp + '_),
    what: &'static str,
    asked: Result<F, lunarlight_forge::Error>,
) -> Result<Option<Listed<T>>, Unpolled>
where
    F: Flow<Error = lunarlight_forge::Error, Output = Option<Listed<T>>>,
{
    match allowed(http, what, asked).await {
        Err(Unasked::Unreachable(_)) => Err(Unpolled::Unreachable(format!(
            "the forge's {what} could not be reached"
        ))),
        read => Ok(read?.ok()),
    }
}

/// `owner` under the API of `reading`, a listing of it read no further than
/// `most` items. The listing is for display and never feeds a decision, so
/// one cut there is unsaid.
fn held(
    (origin, token): Reading<'_>,
    owner: &str,
    most: usize,
) -> Result<lunarlight_forge::Owner, Unpolled> {
    let limits = Limits::new()
        .answer(origin.reading().parse)
        .items(most)
        .pages(most.div_ceil(page(origin.forge())));
    let asked = origin
        .reached(token, limits)
        .and_then(|api| api.organization(owner));
    polled(OWNER, asked)
}

/// Each team of `owner` on the forge of `reading`, at most
/// [`MOST_FORGE_TEAMS`], a GitLab group's the group itself and each under
/// it; none where the forge refuses the listing.
async fn listed(
    http: &(dyn DynHttp + '_),
    reading: Reading<'_>,
    owner: &str,
) -> Result<Option<Vec<lunarlight_forge::Team>>, Unpolled> {
    let named = whole(owner, OWNER)?;
    let (origin, token) = reading;
    if origin.forge() != Forge::GitLab {
        let asked = held(reading, owner, MOST_FORGE_TEAMS)?.teams();
        let listed = read(http, TEAMS, asked).await?;
        return Ok(listed.map(Listed::into_items));
    }
    let ask = |query: &str| {
        let path = format!("/groups/{named}/descendant_groups?{query}");
        Ok(origin.rooted(&path, token))
    };
    let under = (MOST_FORGE_TEAMS - 1, TEAMS);
    let listed = crate::paging::paged::<Grouped>(http, Forge::GitLab, &ask, under).await?;
    let group = |id: Option<u64>, path: &str| lunarlight_forge::Team::new(id, path, path);
    Ok(listed.map(|(groups, _)| {
        std::iter::once(group(None, owner))
            .chain(
                groups
                    .iter()
                    .map(|under| group(Some(under.id), &under.full_path)),
            )
            .collect()
    }))
}

/// The teams of `owner`, read under the API of `reading` through `http`:
/// each with its members' logins on the forge's host, a team the forge
/// names unlike any team herald reads left out; refused, with the
/// permission the token needs, where the forge refuses a listing.
///
/// # Errors
///
/// Where the forge cannot be reached or a listing cannot be read.
pub(crate) async fn teams(
    http: &(dyn DynHttp + '_),
    reading: Reading<'_>,
    owner: &str,
) -> Result<Teamed, Unpolled> {
    let forge = reading.0.forge();
    let refused = Teamed::Refused(permission(forge));
    let Some(listed) = listed(http, reading, owner).await? else {
        return Ok(refused);
    };
    let host = reading.0.host();
    let host = portless(&host);
    let organization = held(reading, owner, MOST_TEAM_MEMBERS)?;
    let mut teams = Teams::new();
    for team in listed {
        let asked = organization.team_members(&team, Membership::Direct);
        let Some(members): Option<Listed<Account>> = read(http, MEMBERS, asked).await? else {
            return Ok(refused);
        };
        let members: Vec<String> = members
            .items()
            .iter()
            .map(|member| format!("{}@{host}", member.login()))
            .collect();
        let name = match forge {
            Forge::GitLab => team.slug().to_owned(),
            Forge::GitHub | Forge::Forgejo => format!("{owner}/{}", team.slug()),
        };
        if let Ok(team) = Team::of(&name, &members) {
            teams.insert(name, team);
        }
    }
    Ok(Teamed::Read(teams))
}

#[cfg(test)]
mod tests;
