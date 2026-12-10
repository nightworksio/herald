# ADR-0118: A repo-variables store writes with a token herald mints as a GitHub App, holding Variables: write on the repository alone

**Status:** Accepted; extends [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md) decision 6's `repo-variables` store and [ADR-0041](0041-an-owner-learns-of-its-repositories-by-push-and-reads-as-a-github-app.md) decision 4; decision 2's permission name amended in place on 2026-12-10
**Date:** 2026-12-06

## Context

The `repo-variables` store writes the repository's Actions variables,
which a workflow's `GITHUB_TOKEN` cannot be given leave to write
(ADR-0005). Its `token` names a secret the operator makes: a personal
access token or a fine-grained token holding the Variables permission,
often on more repositories, or for longer, than the store writes. A
GitHub App's installation token can be asked for with `permissions`
and `repositories` that narrow it, and GitHub answers what it holds
([Create an installation access token for an App](https://docs.github.com/en/rest/apps/apps#create-an-installation-access-token-for-an-app));
its variables endpoints name the Variables repository permission
([Actions variables](https://docs.github.com/en/rest/actions/variables)).
herald already mints narrowed installation tokens for its own writes and
revokes any that GitHub answers holding more (ADR-0068, ADR-0087).

## Decision

1. **`[store] app`.** A `repo-variables` store names either `token`, as
   before, or `app`, a `[github_apps.<name>]` table; a store naming both,
   or neither, is refused at load, naming the key. The App must mint at
   the API the store writes at (`api`, GitHub's own where absent),
   else the config is refused.
2. **Each token holds Variables: write on the one repository.** herald
   mints the App's installation token for the store's repository with
   `permissions: {"actions_variables": "write"}` and
   `repositories: [<name>]`; `actions_variables` is GitHub's name for the
   Variables repository permission
   ([Managing your personal access tokens](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens)).
   A token GitHub answers holding any other permission or repository is
   revoked at once and never written with; the store is then
   unavailable, saying why.
3. **Minted as the store writes, kept in memory.** Each request the store
   sends carries the token minted for the App and repository while it is
   good for more than five minutes, as a source's minted token is
   (ADR-0041 decision 4); then a new one is minted. The token is never
   written to the store or any file.
4. **The doctor says which credential the store writes with:** the
   token's secret, or the App and what its tokens hold.
5. **The App's key is a secret the config reads,** listed beside the
   store's own.

## Alternatives

| Option | Why not |
|--------|---------|
| **Keep `token` alone** | The operator's token holds more than the store writes with, for longer. |
| **Mint the token once per run, before the store opens** | A served host runs for days; a token minted once expires within the hour. |
| **Revoke each token at the end of a run** | A served host has no end of a run; each token expires within the hour GitHub gives it. |
| **Let the App's token hold whatever the installation grants** | A leaked token would reach every repository and permission the App is installed with. |

## Consequences

| Threat | What holds |
|--------|------------|
| A leaked store token | It writes one repository's variables, and expires within the hour |
| An installation granting more than the store needs | The token is narrowed when minted, and one answered holding more is revoked unused |
| An App minting at another host than the store writes at | The config is refused before anything is sent |

## Related

- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the stores
- [ADR-0041](0041-an-owner-learns-of-its-repositories-by-push-and-reads-as-a-github-app.md): `[github_apps.<name>]` and minting
- [ADR-0068](0068-an-operator-signed-in-at-the-forge-re-runs-a-planned-job-once.md): narrowed tokens, revoked where answered wider
- [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md): a write App's narrowed tokens
