# ADR-0100: A generated page names every permission, host and record herald uses, and doctor names this config's

**Status:** Accepted; the Deployments: read a GitHub App delivering deployments needs extended by [ADR-0130](0130-a-forge-source-announces-its-deployments-in-one-vocabulary-each-state-ending-in-a-post-or-editing-one.md); decisions 1 to 4 extended in place to the store's kinds on 2026-12-06
**Date:** 2026-11-27

## Context

What herald may do is written in many places: Slack's Web API methods and
their scopes are a table in `herald-dest-slack` from which the manifest is
built; Discord's permission bits, Matrix power levels and the forges'
read and write permissions appear in audience checks, probes and ADRs
(ADR-0068 decisions 3 and 4, ADR-0087 decision 13). Each destination
reaches only its own hosts (ADR-0007 decision 5). `deny.toml` bans
telemetry crates. No page collects any of it, and SECURITY.md states no
permission.

## Decision

1. **One declared table per kind.** `DestinationKind::PERMITS`,
   `SourceKind::PERMITS` and `StoreKind::PERMITS` are const tables of
   `Permit { feature, platform_permission, why, when }`, each beside the
   kind's `HOSTS` and `CARRIES`; a store's names what keeping its records
   needs, such as repo-variables' Variables: write, git-branch's
   Contents: write, forgejo-branch's `write:repository`, gitlab-branch's
   `api` with the Developer role, DynamoDB's item actions and Postgres's
   table privileges, and a store kept through a host's binding or a file
   names none; Slack's is built from its Web API
   table so the two cannot drift; the forges' write permissions are the
   consts the code mints narrowed tokens with and checks GitHub's answer
   against.
2. **A test per kind** fails where a request in that kind's recorded
   fixtures uses a method or permission its table does not name; for a
   store, where a request its conformance run makes is not one its table
   names.
3. **`.docs/security.md` is generated** by
   `cargo run -p herald-compose --example security` and a test fails where
   the committed page differs, as for the settings reference. It holds,
   per kind of destination, source and store: each permission and why; the hosts it calls, as patterns from
   `Reach::base` and each source's origin; what each request carries; per
   record kind, its fields, the stores that keep it, its retention key and
   default, and whether it is sealed; and a closed list of what herald
   never does, each line asserted by a named test (no telemetry crate, via
   cargo-deny; no request to an undeclared host, via the outbound fence
   tests; no secret in a file, via the wizard and import canary tests; no
   forge write without a `write` credential, via the loader's refusals).
   README's "Security" and SECURITY.md link it.
4. **`herald doctor --permissions`** prints the same for this config
   alone: each credential, the least permission each route and feature
   needs, and each host it reaches, for each destination, each source and
   the `[store]`. A board's living route is a route there (ADR-0056), and
   it pins where it sets no `pin`, as the route itself does.
5. **A GitHub Actions job's own token.** Each permit also says which
   credential makes its requests in a GitHub Actions job (`Permit::job`):
   never the job's own token, the job itself, the source's `token`, or a
   `write` credential. Where that credential can be the job's
   `GITHUB_TOKEN`, it names the entries of the workflow's `permissions:`
   that grant it, each checked against GitHub's workflow syntax page and
   its "Permissions required for GitHub Apps" tables; where no entry can
   (secret scanning alerts, an owner's other repositories, organization
   teams and alerts, the token being limited to the workflow's
   repository) or none is named (Metadata, which `permissions:` has no
   key for; the GraphQL API; packages), it says so with why, and no entry
   is guessed. `.docs/security.md` shows them as a GitHub Actions column
   for each kind with such a permit. `herald doctor --permissions --for
   actions` prints the `permissions:` block one config needs: `contents:
   read` for the checkout of the config, each entry of each request the
   config has `GITHUB_TOKEN` make (a source whose `token` names it and that
   reads as no App, a `write` credential naming it, the job itself), each
   the store needs (a git-branch store pushing with it needs `contents:
   write`) and `contents: write` where `[federation.pages]` commits with
   it; each key at the most access any of them needs and with what needs
   it, then each request no entry grants. Plain `herald doctor` notes each
   request a source makes with `GITHUB_TOKEN` that no entry can grant, such
   as an owner-wide read, and names a GitHub App for that source to read
   as (`app`).

## Alternatives

| Option | Why not |
|--------|---------|
| **A hand-written page** | It would drift from the code the first time a call is added. |
| **Permissions in each destination's docs** | An adopter's security review wants one page. |

## Consequences

- An undeclared call fails CI before it ships.
- A reviewer reads one page for what herald may do, where it goes and
  what it keeps.
- A workflow grants herald's job the least its config needs, read from
  the same tables as the page.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): hosts and the supply chain
- [ADR-0068](0068-an-operator-signed-in-at-the-forge-re-runs-a-planned-job-once.md): write permissions
- [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md): merge queue permissions
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the activity record's fields
