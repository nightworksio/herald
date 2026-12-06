# ADR-0117: `herald init` and `herald doctor --online` read whether the repository's Actions settings allow herald's Action, and say unknown where they cannot tell

**Status:** Accepted; extends [ADR-0091](0091-herald-init-writes-a-first-config-and-its-workflow-and-posts-one-test-message.md) decision 5 and [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md)
**Date:** 2026-12-06

## Context

A repository or its organization may limit the actions a workflow runs.
GitHub's REST API answers the repository's settings at `GET
/repos/{owner}/{repo}/actions/permissions`, with `enabled`,
`allowed_actions` (one of `all`, `local_only`, `selected`) and
`sha_pinning_required`; where `allowed_actions` is `selected`, `GET
/repos/{owner}/{repo}/actions/permissions/selected-actions` answers
`github_owned_allowed`, `verified_allowed` and `patterns_allowed`. The
organization's settings are at `GET /orgs/{org}/actions/permissions` and
its `selected-actions`, with `enabled_repositories`. A classic token reads
the repository's with the `repo` scope and the organization's with
`admin:org`
([Actions permissions](https://docs.github.com/en/rest/actions/permissions?apiVersion=2022-11-28)).
GitHub's settings page says actions created by GitHub are in the
`actions` and `github` organizations, that `*` matches patterns and `!`
blocks them, that only the actions the list names are allowed, and that
an organization's or enterprise's policy may override the repository's
([Managing GitHub Actions settings for a repository](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository)).
A workflow naming an action its settings refuse fails at its start, so a
first run's workflow can fail on its first release with nothing in herald
having said why.

## Decision

1. **What is read.** `herald init`, writing a GitHub workflow, and
   `herald doctor --online`, run where `herald.toml`'s directory has a
   GitHub `origin`, read the repository's Actions settings with the token
   in `GITHUB_TOKEN`. `init` asks of `nightworksio/herald` at the commit
   it pins and of the checkout at its pin; `doctor` asks of
   `nightworksio/herald` at each ref a step of the repository's
   `.github/workflows` names it at, and at any ref where none names it.
   The API is GitHub's own for
   `github.com`, `https://api.<host>` for a GHE.com tenant, and for a
   GitHub Enterprise Server the `api` of a GitHub source whose host is the
   origin's. `init` reads at the API it asks for where that is GitHub's
   own or a GHE.com tenant's, or where the operator gave it, by `--api` or
   by answering the question; an API `--yes` took from the origin's host
   alone is not sent the token, and the settings are said to be unknown.
2. **A mistake only where the settings plainly refuse.** These are
   mistakes: Actions turned off for the repository; `local_only` on
   GitHub's own API for an action of another owner; a `selected` list
   whose `!` pattern matches the action at every ref; a list that names
   the action in no pattern, neither allows GitHub's own actions for one
   of `actions` or `github` nor allows verified creators. Each says how
   to allow it, as with the pattern `<action>@*`.
3. **Unknown, with why, where herald cannot tell.** A pattern matching
   the action at some refs or in some letter cases alone, a `!` pattern
   doing so, verified creators allowed for an action of another owner,
   `local_only` off GitHub's own API (where a copy of the action may be
   held in the enterprise), an `allowed_actions` herald does not know,
   and settings that cannot be read are each said to be unknown, naming
   why. `GITHUB_TOKEN` unset is said the same way, naming the scope.
4. **The organization's settings are said, never taken for the
   repository's.** Where the repository's cannot be read, the
   organization's are read and said beside the unknown, as what the
   organization allows, and the repository's own settings decide.
5. **Pins.** Where the settings require full commit pins, a note says so;
   the workflow `init` writes pins every action by commit.
6. **Where nothing is read.** In a GitHub Actions run (`GITHUB_ACTIONS`),
   whose workflow already started under the settings; for an origin on
   GitLab or Forgejo, or on a host no GitHub source of the config reads;
   and for `init --print`.

## Alternatives

| Option | Why not |
|--------|---------|
| **Say a mistake wherever the list does not plainly allow herald** | A pattern pinned to a tag, a letter case GitHub may fold, or a verified creator may well allow it; a mistake there would be a guess. |
| **Take the organization's settings for the repository's** | The repository may narrow them, and the enterprise above both may override them. |
| **Ask for a token on the command line** | `GITHUB_TOKEN` is what `gh` and the Action already set, and no flag holds a secret's value. |
| **Stop `init` on a refusal** | The files are right either way; the setting is the operator's to change, and `init` says how. |

## Consequences

| Threat | What holds |
|--------|------------|
| A first release's workflow failing at its start on a refused action | `init` says the refusal before it writes, and `doctor --online` says it after |
| herald misjudging a setting it cannot read | It says unknown and why, never allowed or refused |
| The token's reach | Every request is a `GET` with the token in `GITHUB_TOKEN`, sent only to GitHub's own API, a GHE.com tenant's, or an API the operator or the config named; nothing is written |

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): the doctor
- [ADR-0091](0091-herald-init-writes-a-first-config-and-its-workflow-and-posts-one-test-message.md): `herald init` and the workflow it writes
