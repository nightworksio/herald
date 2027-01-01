//! A reconcile's listing of a repository's open pull requests, each page
//! asked conditional on what it was last answered with, and each changed
//! pull request read in full (ADR-0061).

use herald_core::{Pull, Validators, Visibility};
use herald_kinds::{Relisted, Unpolled};
use herald_ports::Answering as _;
use lunarlight_forge::{List, Listed, PullRequest, Which};
use lunarlight_http::DynHttp;

use super::Opened;
use super::{PAGE, ReadPath, Renamed, github, listed_more, listing};
use crate::Forge;
use crate::asked::{numbered, paged};
use crate::described::seen_by;
use crate::forge::validators;

impl Opened<'_> {
    /// Its open pull requests, at most `most_open`, each read as far as its
    /// listing reads it: unchanged where every page `validators` holds is,
    /// and else listed whole, a page already answered in full read once. Who
    /// may see the repository is the strictest any of them states.
    ///
    /// # Errors
    ///
    /// Where a page could not be asked or read.
    pub async fn relisted(
        &self,
        http: &(dyn DynHttp + '_),
        validators_kept: &[Validators],
    ) -> Result<Relisted, Unpolled> {
        let (forge, what) = (self.origin.forge(), self.what());
        let repository = self.origin.paged(self.token, PAGE)?;
        let query = Paged {
            forge,
            what,
            pages: self.most_open.div_ceil(PAGE),
            list: repository.pulls(Which::Open),
        };
        let Some((pages, validators)) = query.relisted(http, validators_kept).await? else {
            return Ok(Relisted::Unchanged);
        };
        let listed: Vec<PullRequest> = pages.into_iter().flat_map(Listed::into_items).collect();
        let named = (self.project, self.origin.path());
        let seen = self.visibility.unwrap_or(Visibility::Private);
        let mut pulls = listed
            .iter()
            .map(|one| listing::pull((forge, what), one, named, seen))
            .collect::<Result<Vec<Pull>, _>>()
            .map_err(Unpolled::unreadable)?;
        pulls.truncate(self.most_open);
        Ok(Relisted::Listed {
            pulls,
            repository: listed
                .iter()
                .find_map(PullRequest::repository_id)
                .map(|id| id.to_string()),
            visibility: listed
                .iter()
                .filter_map(PullRequest::base_visibility)
                .map(seen_by)
                .max(),
            validators,
        })
    }

    /// `pulls`, as [`Opened::relisted`] found them, each read in full: as
    /// listed on GitLab, whose listing reads them so, with its merge train
    /// entry where it reads them; through GitHub's GraphQL a page of them a
    /// request, and the old paths of renamed files over REST, at most
    /// `most_pulls` of them; else each one's reviews and checks. One
    /// GraphQL holds no pull request for is left out.
    ///
    /// # Errors
    ///
    /// Where one could not be asked or read.
    pub async fn completed(
        &self,
        http: &(dyn DynHttp + '_),
        mut pulls: Vec<Pull>,
    ) -> Result<Vec<Pull>, Unpolled> {
        match self.read_path() {
            ReadPath::Listing => {
                self.furthered(http, &mut pulls).await?;
                Ok(pulls)
            }
            ReadPath::Detailed => {
                for pull in &mut pulls {
                    self.detailed(http, pull).await?;
                }
                Ok(pulls)
            }
            ReadPath::Graphql => {
                let named = (self.project, self.origin.path(), self.visibility);
                let mut read = Vec::new();
                let mut renamed = Renamed::new();
                for chunk in pulls.chunks(PAGE) {
                    let numbers: Vec<u64> = chunk.iter().map(|pull| pull.number).collect();
                    let query = github::numbering(self.origin.path(), &numbers, self.ask());
                    let data = self.graphed(http, query).await?;
                    let (pulls, found) =
                        github::numbered(data, named).map_err(Unpolled::unreadable)?;
                    read.extend(pulls);
                    renamed.extend(found);
                }
                self.renames_read(http, &mut read, &renamed).await?;
                Ok(read)
            }
        }
    }
}

/// A listing a reconcile asks a page at a time, each conditional on what
/// it was last answered with.
pub(super) struct Paged<T> {
    /// The forge that lists it.
    pub(super) forge: Forge,
    /// What it is read as.
    pub(super) what: &'static str,
    /// The most pages it reads.
    pub(super) pages: usize,
    /// The listing, read no further than one page of [`PAGE`] items.
    pub(super) list: List<T>,
}

/// The pages a listing asked again read, each with the validators it was
/// answered with.
type Pages<T> = (Vec<Listed<T>>, Vec<Validators>);

impl<T> Paged<T> {
    /// Its pages, asked through `http`: none where every page `kept` holds
    /// validators for is unchanged, and else each page with the validators
    /// it was answered with, a page already answered in full read once.
    ///
    /// # Errors
    ///
    /// Where a page could not be asked or read.
    pub(super) async fn relisted(
        mut self,
        http: &(dyn DynHttp + '_),
        kept: &[Validators],
    ) -> Result<Option<Pages<T>>, Unpolled> {
        let mut changed = None;
        for (index, validators) in kept.iter().take(self.pages).enumerate() {
            let request = numbered(&mut self.list, index + 1).conditional(
                validators.etag.as_deref(),
                validators.last_modified.as_deref(),
            );
            let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
            if !Forge::unchanged(&answer) {
                changed = Some((index + 1, answer));
                break;
            }
        }
        if changed.is_none() && !kept.is_empty() {
            return Ok(None);
        }
        let mut pages = Vec::new();
        let mut answered = Vec::new();
        for number in 1..=self.pages {
            let answer = match changed.take_if(|(at, _)| *at == number) {
                Some((_, answer)) => answer,
                None => http
                    .answer(numbered(&mut self.list, number))
                    .await
                    .map_err(Unpolled::unreachable)?,
            };
            answered.push(validators(&answer));
            let page = paged(self.what, &mut self.list, answer)?;
            let more = listed_more(self.forge, page.items().len());
            pages.push(page);
            if !more {
                break;
            }
        }
        Ok(Some((pages, answered)))
    }
}

#[cfg(test)]
mod tests;
