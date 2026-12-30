//! What signs a viewer in to the status page at a forge source's forge, by
//! its device flow or by its web redirect, and reads with the viewer's own
//! token the repositories they administer (ADR-0099 decision 6).

use herald_ports::{Boxed, OperatorToken};
use lunarlight_http::DynHttp;
use lunarlight_secret::Secret;
use lunarlight_signin::Provider;

use crate::rerunning::SignsIn;
use crate::source::Unpolled;

/// What a source that signs no viewer in refuses with.
pub const UNVIEWED: &str = "the status page's sign-in is through a GitHub or GitLab source alone; name one in [status] sign_in.source";

/// The status page's sign-in client at a source's forge, as the config
/// names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewing<'a> {
    /// The OAuth client id.
    pub client_id: &'a str,
    /// The forge's web root, where the config names one in place of the
    /// one its API gives.
    pub web: Option<&'a str>,
}

/// What signs a viewer in at a forge and reads, with their token, whether
/// they administer a repository.
pub trait Viewer: SignsIn {
    /// The host the forge names its repositories on, such as `github.com`.
    fn host(&self) -> String;

    /// The base URL of the forge's API, which a viewer's role is read at.
    fn api(&self) -> &str;

    /// The forge as a provider viewers sign in at, which sends them back to
    /// `callback`, asked as the client that holds `secret` where there is
    /// one.
    ///
    /// # Errors
    ///
    /// Where it names no sign-in, or its web root is not one a credential
    /// is sent below.
    fn provider(
        &self,
        callback: &str,
        secret: Option<Secret<String>>,
    ) -> Result<Provider, Unpolled>;

    /// Whether the viewer holding `token` holds `admin` on `repository`,
    /// asked through `api` with that token: not where the forge answers
    /// that it finds no such repository for them.
    ///
    /// # Errors
    ///
    /// Where the forge could not be asked, or answered anything else that
    /// is not their role.
    fn administers<'a>(
        &'a self,
        api: &'a dyn DynHttp,
        token: &'a OperatorToken,
        repository: &'a str,
    ) -> Boxed<'a, Result<bool, Unpolled>>;
}
