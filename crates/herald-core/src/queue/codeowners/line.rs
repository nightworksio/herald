//! An owner a CODEOWNERS line names, by what it names.

/// An owner a CODEOWNERS line names, by what it names, as its forge writes
/// it.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(tag = "kind", content = "written", rename_all = "lowercase")]
pub enum CodeOwner {
    /// A team or a group: `@org/team` on GitHub, Forgejo and Gitea,
    /// `@group/subgroup` on GitLab.
    Team(String),
    /// A person by login: `@login` on GitHub, Forgejo and Gitea.
    Person(String),
    /// A GitLab `@name`: a person or a top-level group, which the file
    /// alone does not tell apart.
    Either(String),
    /// A person by email address.
    Email(String),
    /// A GitLab role, `@@developer`.
    Role(String),
}

impl CodeOwner {
    /// The owner as its forge writes it; a Forgejo owner written without
    /// its `@` gains one.
    #[must_use]
    pub fn written(&self) -> &str {
        match self {
            Self::Team(written)
            | Self::Person(written)
            | Self::Either(written)
            | Self::Email(written)
            | Self::Role(written) => written,
        }
    }
}
