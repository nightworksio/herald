//! What a config needs a GitHub Actions job's `permissions:` to grant the
//! job's own token, `GITHUB_TOKEN` (ADR-0100).

use std::fmt;

use herald_kinds::{Entry, GITHUB_TOKEN, Grant, JobPermission};

use crate::{Config, Needs, Role};

/// What has a job's own token need an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grantee {
    /// The checkout of the repository the config is read from.
    Checkout,
    /// A destination or source, by its role and name.
    Table(Role, String),
    /// The store.
    Store,
    /// The static signed log `[federation.pages]` commits.
    Pages,
}

/// A request a job's own token makes that no entry grants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ungranted {
    /// What has the token make it.
    pub holder: Grantee,
    /// What herald does with it.
    pub feature: &'static str,
    /// Why no entry grants it: [`Grant::Cannot`] or [`Grant::Unnamed`].
    pub grant: Grant,
}

/// What a config needs a GitHub Actions job's `permissions:` to grant the
/// job's own token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    /// Each entry, at the most access any holder needs, with each holder
    /// needing it, in key order.
    pub entries: Vec<(Entry, Vec<Grantee>)>,
    /// Each request the job's token makes that no entry grants.
    pub ungranted: Vec<Ungranted>,
}

/// What `config`, needing `needs` at each platform, needs a GitHub Actions
/// job's `permissions:` to grant the job's own token: `contents: read` for
/// the checkout the config is read from, each entry of each request the
/// token makes for a destination or source, each the store's options say
/// it needs, and
/// `contents: write` where `[federation.pages]` commits with it.
#[must_use]
pub fn granted(config: &Config, needs: &[Needs]) -> Granted {
    let mut wanted = vec![(Entry::read(JobPermission::Contents), Grantee::Checkout)];
    let mut either = Vec::new();
    let mut ungranted = Vec::new();
    for needed in needs.iter().filter(|needed| needed.role != Role::Store) {
        let holder = Grantee::Table(needed.role, needed.name.clone());
        let granting = needed
            .needs
            .iter()
            .filter(|need| need.job)
            .filter_map(|need| Some((need.permit.feature, need.permit.job.grant()?)));
        for (feature, grant) in granting {
            match grant {
                Grant::Entries(entries) => {
                    wanted.extend(entries.iter().map(|entry| (*entry, holder.clone())));
                }
                Grant::Any(entries) => either.push((*entries, holder.clone())),
                grant => ungranted.push(Ungranted {
                    holder: holder.clone(),
                    feature,
                    grant: *grant,
                }),
            }
        }
    }
    wanted.extend(
        config
            .store
            .job()
            .iter()
            .map(|entry| (*entry, Grantee::Store)),
    );
    if config
        .federation
        .pages
        .as_ref()
        .is_some_and(|pages| pages.branch.is_some() && pages.token_name() == GITHUB_TOKEN)
    {
        wanted.push((Entry::write(JobPermission::Contents), Grantee::Pages));
    }
    for (entries, holder) in either {
        let chosen = entries
            .iter()
            .find(|entry| wanted.iter().any(|(granted, _)| entry.granted_by(granted)))
            .or_else(|| entries.first());
        if let Some(entry) = chosen {
            wanted.push((*entry, holder));
        }
    }
    let mut entries: Vec<(Entry, Vec<Grantee>)> = Vec::new();
    for (entry, holder) in wanted {
        match entries
            .iter_mut()
            .find(|(kept, _)| kept.permission == entry.permission)
        {
            Some((kept, holders)) => {
                kept.access = kept.access.max(entry.access);
                if !holders.contains(&holder) {
                    holders.push(holder);
                }
            }
            None => entries.push((entry, vec![holder])),
        }
    }
    entries.sort_by_key(|(entry, _)| entry.permission);
    Granted { entries, ungranted }
}

impl fmt::Display for Grantee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checkout => f.write_str("the checkout of the config"),
            Self::Table(Role::Destination, name) => write!(f, "destination `{name}`"),
            Self::Table(Role::Source, name) => write!(f, "source `{name}`"),
            Self::Table(Role::Store, _) | Self::Store => f.write_str("the store"),
            Self::Pages => f.write_str("`[federation.pages]`"),
        }
    }
}
