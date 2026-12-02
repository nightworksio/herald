//! What each forge documents an import's reads and writes need, as
//! refusals, `--print` and `.docs/import.md` state it (ADR-0097 decisions
//! 4 and 6). Where a forge's documentation says nothing, the line says so,
//! and names what its API's code takes where that was read instead.

use herald_sources_forge::Forge;

/// What reading `forge`'s hooks needs.
pub(crate) const fn reading(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => {
            "GitHub documents the Webhooks permission (read) on the repository for its hooks, and on the organization, held by an organization owner, for the organization's"
        }
        Forge::GitLab => {
            "GitLab documents the Maintainer or Owner role on the project for its hooks and integrations, and the Owner role on the group for the group's hooks; its documentation names no token scope for them, and read_api is the scope it documents as granting read access to the API"
        }
        Forge::Forgejo => {
            "Forgejo's documentation names no role or scope for hooks; its token-scope page puts /repos/* under read:repository and orgs/* under read:organization, and its API lets a repository's owner or admin collaborators list the repository's hooks and an organization's owners the organization's"
        }
    }
}

/// What storing a URL into `forge`'s secret store needs.
pub(crate) const fn storing(forge: Forge) -> &'static str {
    match forge {
        Forge::GitHub => {
            "a GitHub App installation token herald mints for the one repository, holding secrets: write, repository_hooks: read and metadata: read; GitHub documents the Secrets permission (write) to write a secret and (read) for the repository's public key, and the Webhooks permission (read) for a hook's configuration"
        }
        Forge::GitLab => {
            "a token holding the api scope alone, of a user with the Maintainer role on the project: GitLab documents the Maintainer role for a project's CI/CD variables; its documentation names no scope for the variables API, and api is the one scope it documents as granting write access to the API"
        }
        Forge::Forgejo => {
            "a token holding write:repository, of the repository's owner: Forgejo's documentation names no role or scope for Actions secrets; its token-scope page puts /repos/* under write:repository, and its API lets the repository's owner, or a site administrator, write an Actions secret"
        }
    }
}
