//! Microsoft's clouds and Microsoft Entra's client credentials grant.

use herald_core::Declined;
use herald_ports::{Request, Secret};
use jiff::SignedDuration;

use crate::{asking, form};

/// Microsoft Entra, the service apps sign in at, as a refusal names it.
pub const SIGN_IN: &str = "Microsoft's sign-in service";

/// The longest a token is held, as Microsoft gives one for 3600 seconds
/// (<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0>,
/// "Step 2").
pub const LIFETIME: SignedDuration = SignedDuration::from_secs(3600);

/// A Microsoft cloud, each with its own sign-in and Microsoft Graph hosts
/// (<https://learn.microsoft.com/en-us/graph/deployments>). Office 365 GCC
/// signs in and reaches Graph at the public cloud's hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cloud {
    /// Microsoft's public cloud.
    #[default]
    Public,
    /// Office 365 GCC High, on Azure Government (US Government L4).
    GccHigh,
    /// The Department of Defense's environment, on Azure Government (US
    /// Government L5).
    Dod,
    /// Microsoft's cloud in China, operated by 21Vianet.
    China,
}

impl Cloud {
    /// The base URL of its sign-in service.
    #[must_use]
    pub const fn login(self) -> &'static str {
        match self {
            Self::Public => "https://login.microsoftonline.com",
            Self::GccHigh | Self::Dod => "https://login.microsoftonline.us",
            Self::China => "https://login.chinacloudapi.cn",
        }
    }

    /// The base URL of its Microsoft Graph.
    #[must_use]
    pub const fn graph(self) -> &'static str {
        match self {
            Self::Public => "https://graph.microsoft.com",
            Self::GccHigh => "https://graph.microsoft.us",
            Self::Dod => "https://dod-graph.microsoft.us",
            Self::China => "https://microsoftgraph.chinacloudapi.cn",
        }
    }
}

/// An app signing in with its client secret, for a token to a resource.
#[derive(Debug, Clone, Copy)]
pub struct App<'a> {
    /// The sign-in service's base URL.
    pub login: &'a str,
    /// The tenant it signs in under.
    pub tenant: &'a str,
    /// Its app registration's id.
    pub client_id: &'a str,
    /// Its client secret.
    pub secret: &'a Secret,
    /// The resource its token is for, which its scope names.
    pub resource: &'a str,
}

impl App<'_> {
    /// The sign-in asking for its token: the client credentials grant for
    /// its resource's `.default`, its body sealed
    /// (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>).
    ///
    /// # Errors
    ///
    /// Where its tenant is no path segment.
    pub fn signing_in(&self, what: &'static str) -> Result<Request, Declined> {
        let tenant = Declined::segment(self.tenant, what)?;
        let scope = format!("{}/.default", self.resource.trim_end_matches('/'));
        let body = form(&[
            ("grant_type", "client_credentials"),
            ("client_id", self.client_id),
            ("client_secret", self.secret.expose()),
            ("scope", &scope),
        ]);
        Ok(asking(
            format!(
                "{}/{tenant}/oauth2/v2.0/token",
                self.login.trim_end_matches('/')
            ),
            body,
        ))
    }
}
