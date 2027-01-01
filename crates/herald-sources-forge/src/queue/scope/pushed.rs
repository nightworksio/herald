//! The members an owner's overview reads one by one: those a view shows a
//! pull request of, its newest pushed, or for a view that holds only some
//! of them the first by name (ADR-0066, ADR-0067); and its capacity
//! overview over them.

use herald_core::{Capacity, Listed, Overviews, Owner};
use herald_kinds::{Asked, Most, Unpolled};
use lunarlight_forge::{OwnedRepository, RepositoryOrder};
use lunarlight_http::DynHttp;

use super::Scoped;
use crate::Forge;
use crate::asked::found;
use crate::queue::capacity::counted;

/// What an owner's repositories, the newest pushed first, are read as.
const PUSHED: &str = "an owner's repositories, the newest pushed first";

/// Which of an owner's members an overview reads one by one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Chosen {
    /// Those the view shows a pull request of.
    Shown,
    /// The newest pushed, at most `most`.
    Pushed {
        /// The most read.
        most: usize,
    },
    /// The first by name of those the view holds, at most `most`: what it
    /// reads in place of the newest pushed where it holds only some, so the
    /// push times of those it hides choose nothing.
    Held {
        /// The most read.
        most: usize,
    },
}

impl Chosen {
    /// What it reads for a view that holds only some members where
    /// `narrowed` says so.
    pub(super) const fn within(self, narrowed: bool) -> Self {
        match self {
            Self::Pushed { most } if narrowed => Self::Held { most },
            _ => self,
        }
    }
}

impl Scoped {
    /// The newest pushed `most` of the repositories of the owner, of the kind
    /// `owner`, a group's subgroups' too, asked through `http`.
    async fn pushed(
        &self,
        http: &(dyn DynHttp + '_),
        owner: Owner,
        most: usize,
    ) -> Result<Vec<OwnedRepository>, Unpolled> {
        let held = self.owner(owner, self.root.one_page(most))?;
        let listing = held.repositories_by_rest();
        let listing = match owner {
            Owner::Organization => listing.with_subgroups(),
            Owner::User => listing,
        };
        let listed = found(http, PUSHED, listing.ordered(RepositoryOrder::Pushed)).await?;
        Ok(listed.into_items())
    }

    /// The members of `asked.scope` `chosen` names: those of `shown`, the
    /// newest pushed of them asked through `http`, at most `most`, or for a
    /// narrowed scope the first `most` by name with nothing asked; on
    /// Forgejo the first `most` its membership record keeps.
    pub(super) async fn chosen_members<'a>(
        &self,
        http: &(dyn DynHttp + '_),
        (asked, shown): (Asked<'a>, &[&str]),
        chosen: Chosen,
    ) -> Result<Vec<&'a Listed>, Unpolled> {
        let Some(scope) = asked.scope else {
            return Ok(Vec::new());
        };
        let held = |path: &str| {
            scope
                .members
                .iter()
                .find(|member| member.path.eq_ignore_ascii_case(path))
        };
        match chosen.within(scope.narrowed) {
            Chosen::Shown => Ok(shown.iter().filter_map(|path| held(path)).collect()),
            Chosen::Held { most } => {
                let mut named: Vec<&Listed> = scope.members.iter().collect();
                named.sort_by_cached_key(|member| member.path.to_ascii_lowercase());
                Ok(named.into_iter().take(most).collect())
            }
            Chosen::Pushed { most } => {
                if self.forge() == Forge::Forgejo {
                    return Ok(scope.members.iter().take(most).collect());
                }
                let pushed = self.pushed(http, scope.owner, most).await?;
                Ok(pushed
                    .iter()
                    .filter_map(|repository| held(repository.path()))
                    .take(most)
                    .collect())
            }
        }
    }

    /// The capacity overview of the members `capacity` names, each read
    /// through `http`.
    pub(super) async fn capacity_of(
        &self,
        http: &(dyn DynHttp + '_),
        (asked, shown): (Asked<'_>, &[&str]),
        capacity: Capacity,
    ) -> Result<Overviews, Unpolled> {
        let chosen = match capacity {
            Capacity::Shown => Chosen::Shown,
            Capacity::Members { most } => Chosen::Pushed { most },
        };
        let members = self.chosen_members(http, (asked, shown), chosen).await?;
        let mut all = Vec::new();
        for member in members {
            let origin = self.origin(&member.path);
            let opened = self.reading(&origin, ("", member.visibility), (Most::default(), false));
            all.push(opened.capacity(http, member.visibility).await?);
        }
        Ok(counted(all))
    }
}
