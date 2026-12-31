use serde::Deserialize;

use crate::forge::Api;

pub(crate) const API: Api = Api {
    url: herald_wire::github::API,
    page: "per_page",
    event: "GitHub's release event",
    repository: "GitHub's repository",
    releases: "GitHub's releases",
    release: "GitHub's release",
    tags: "GitHub's tags",
    tag: "GitHub's tag",
    listing: "GitHub's repositories",
    file: "GitHub's file",
    packages: "GitHub's packages",
    versions: "GitHub's package versions",
    listed_page: std::num::NonZeroUsize::new(100).unwrap(),
};

/// The kind of account GitHub names a bot's or an app's.
const BOT: &str = "Bot";
/// What a bot's login ends with, on Forgejo too, which names no account
/// kind.
const BOT_SUFFIX: &str = "[bot]";

/// An account, as GitHub and Forgejo name one.
#[derive(Deserialize)]
pub(crate) struct Account {
    pub(crate) login: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl Account {
    /// Whether it is a bot's or an app's.
    pub(crate) fn bot(&self) -> bool {
        bot(self.kind.as_deref(), &self.login)
    }
}

/// Whether the account `login`, of the kind `kind` where the forge names
/// one, is a bot's or an app's.
pub(crate) fn bot(kind: Option<&str>, login: &str) -> bool {
    kind == Some(BOT) || login.ends_with(BOT_SUFFIX)
}

/// A label, as GitHub and Forgejo name one.
#[derive(Deserialize)]
pub(crate) struct Label {
    pub(crate) name: String,
}
