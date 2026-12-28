//! Every repository a registry's catalog lists, each polled on its own as
//! an owner's members are (ADR-0042).

use std::collections::BTreeMap;
use std::sync::Arc;

use herald_core::{Listed, Listing, Origin, Owner, Selection};
use herald_kinds::{Expand, Expanded, Poll, Probed, Unlisted, Unpolled};
use herald_ports::Boxed;
use herald_wire::oci::{PassedOver, Reached, Uncatalogued};
use jiff::SignedDuration;
use lunarlight_http::DynHttp;

use super::image::Image;
use super::options::OciOptions;

/// Every repository a registry's catalog lists that the selection takes.
#[derive(Debug)]
pub(crate) struct Catalogued {
    reached: Arc<Reached>,
    selection: Selection,
    options: OciOptions,
}

impl Catalogued {
    /// The catalog of `reached`, taken as `options` say.
    pub(crate) fn new(reached: Arc<Reached>, options: &OciOptions) -> Self {
        Self {
            reached,
            selection: options.selection().unwrap_or_default(),
            options: options.clone(),
        }
    }

    fn image(&self, repository: &Listed) -> Image {
        Image::new(
            Arc::clone(&self.reached),
            repository.path.clone(),
            repository.visibility,
        )
    }

    /// The repository `name`, as a member named by its full path, which
    /// `include` and `exclude` match.
    fn member_of(&self, name: String) -> Listed {
        Listed {
            id: name.clone(),
            name: name.clone(),
            path: name,
            topics: Vec::new(),
            properties: BTreeMap::new(),
            visibility: self.reached.visibility,
            archived: false,
            fork: false,
            template: false,
            language: None,
            linked: None,
        }
    }

    async fn list(&self, http: &dyn DynHttp) -> Result<Expanded, Unlisted> {
        let most_listed = self.options.most_listed();
        let listing = self
            .reached
            .catalog(http, most_listed.get())
            .await
            .map_err(|why| match why {
                Uncatalogued::Over => Unlisted::Over(format!(
                    "the registry's catalog lists more than {most_listed} repositories, most_listed; raise it"
                )),
                Uncatalogued::Failed(failure) => Unlisted::Failed(Unpolled::unread(failure)),
            })?;
        let notes = passed_over(listing.passed_over());
        let members: Vec<Listed> = listing
            .into_entries()
            .into_iter()
            .map(|name| self.member_of(name))
            .filter(|repository| self.selection.takes(repository))
            .collect();
        let most_members = self.options.most_members();
        if members.len() > most_members.get() {
            return Err(Unlisted::Over(format!(
                "{} repositories of the catalog are taken, more than most_members, {most_members}; raise it, or narrow include and exclude",
                members.len()
            )));
        }
        Ok(Expanded::Listed {
            members,
            owner: Owner::Organization,
            pages: Vec::new(),
            file: None,
            missing: Vec::new(),
            notes,
        })
    }

    /// What reaching the first repository the catalog names finds wrong;
    /// nothing where the catalog names none or cannot be listed, which its
    /// listing reports.
    async fn check(&self, http: &dyn DynHttp) -> Vec<Probed> {
        match self.reached.first_catalogued(http).await {
            Some(name) => self.image(&self.member_of(name)).check(http).await,
            None => Vec::new(),
        }
    }
}

/// What the doctor says of the names a catalog holds that no request can
/// ask a registry for, `passed` over.
fn passed_over(passed: &PassedOver) -> Vec<String> {
    let names: Vec<String> = passed
        .names()
        .iter()
        .map(|name| format!("{name:?}"))
        .collect();
    if names.is_empty() {
        return Vec::new();
    }
    let more = match passed.count() - names.len() {
        0 => String::new(),
        unnamed => format!(" and {unnamed} more"),
    };
    vec![format!(
        "the registry's catalog names {}{more}, which no registry takes as a repository's name and herald leaves out",
        names.join(", ")
    )]
}

impl Expand for Catalogued {
    fn api(&self) -> &str {
        &self.reached.registry
    }

    fn bases(&self) -> &[String] {
        &self.reached.bases
    }

    fn owner_key(&self) -> &'static str {
        "catalog"
    }

    fn pushed(&self) -> bool {
        false
    }

    fn keep_members(&self) -> SignedDuration {
        self.options.keep_members()
    }

    fn remembered(&self) -> usize {
        self.reached.reading.remembered
    }

    fn listed<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        _known: Option<&'a Listing>,
    ) -> Boxed<'a, Result<Expanded, Unlisted>> {
        Box::pin(self.list(http))
    }

    fn member(&self, repository: &Listed) -> Arc<dyn Poll> {
        Arc::new(self.image(repository))
    }

    fn origin(&self, repository: &Listed) -> Origin {
        self.image(repository).origin()
    }

    fn project(&self, repository: &Listed) -> Result<String, String> {
        Ok(self.image(repository).project().to_owned())
    }

    fn takes(&self, repository: &Listed) -> bool {
        self.selection.takes(repository)
    }

    fn fingerprint(&self) -> String {
        herald_core::digest(&format!(
            "oci\n{}\n{:?}\n{:?}\n{}",
            self.reached.registry,
            self.selection,
            self.reached.visibility,
            self.reached.listed_page
        ))
    }

    fn probed<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Vec<Probed>> {
        Box::pin(self.check(http))
    }
}
