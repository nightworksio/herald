# ADR-0136: The Action deploys a Worker or a Deno Deploy app from the release's attested archive, and puts herald on the PATH

**Status:** Accepted; extends decision 2 of [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md); decision 3's Worker file amended in place on 2026-12-10
**Date:** 2026-12-06

## Context

A release attaches the Worker's archives and Deno's, each attested by
herald's reusable build workflow (ADR-0101, ADR-0131). An operator who
deploys one downloads it, checks it, puts their config and their
`wrangler.toml` beside it and runs wrangler, or posts it to Deno Deploy, by
hand or in a workflow of their own, where nothing checks that what is
deployed is what the release attested. herald's Action already fetches a
release's binary and verifies its attestation before it runs it
(ADR-0009), but leaves the binary where no later step finds it.

## Decision

1. **`command: deploy` deploys a release's archive.** `host` names where:
   `worker`, a Cloudflare Worker, or `deno`, a Deno Deploy app. `models:
   true` deploys the Worker built with the `models` feature.
2. **Only a release deploys.** The Action called where no release is
   chosen, at a commit no release is on or any other ref it would build,
   refuses a deploy before it builds anything.
3. **doctor checks first.** `herald doctor --layer <host>` checks the
   config with the release's binary, reading `tree`'s
   `worker/wrangler.toml` as the Worker's own where `tree` holds one
   ([ADR-0116](0116-doctor-reads-the-worker-s-own-wrangler-toml-for-its-cron-triggers-and-the-bindings-the-config-reaches-through.md));
   a gap or a mistake it finds stops the deploy before the archive is
   downloaded.
4. **The archive is checked as the binary is.** It is downloaded from the
   release, checked against `SHA256SUMS`, and its attestation verified for
   herald's release-build workflow at the release's tag, and at the pinned
   commit where the Action is pinned to one, with no self-hosted runner;
   only then is it extracted.
5. **The operator's files are laid over it, and replace only their own.**
   `tree`, a directory of the repository laid out as `deploy/` is, is laid
   over the archive; it replaces none of the archive's files but
   `worker/wrangler.toml` and `worker/files.mjs`, and any other it holds
   stops the deploy. The config is put where the entry point reads it:
   `worker/herald.toml` for a Worker, the archive's root for Deno.
6. **Each credential goes to the one program that sends it.**
   `cloudflare-api-token` and `cloudflare-account-id` reach wrangler alone,
   run from `worker/` at the version `deploy/tools` locks on Node 24.
   `deno-token` and `deno-app` reach the Action's Deno Deploy client alone,
   which posts every file as an asset of a new revision of the app to
   `api.deno.com` and waits until it starts. The Action's `token` reaches
   `gh` alone. herald, npm and every other step see none of them. A
   credential of the other host, or any deploy input on another command, is
   refused.
7. **A pull request's job deploys nothing.** A job a `pull_request` or
   `pull_request_target` event starts may run a pull request's code, so a
   deploy there is refused, as a write step is (ADR-0087).
8. **herald is on the PATH.** On every command the Action puts the
   binary's directory on the job's `PATH`, and names the binary and its
   version, as `herald --version` says it, as the outputs `binary` and
   `version`.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **A deploy command in herald itself** | herald would carry a Cloudflare and a Deno Deploy client for a step the Action runs once per change, and its own binary would vouch for the archive. |
| **The Deno CLI's `deno deploy`** | The Action would set up Deno for one request whose shape herald's live check already proves against Deno Deploy's API. |
| **`npx wrangler@<version>`** | It pins a version but no integrity, where `deploy/tools`'s lockfile pins both and is the one the live checks deploy with. |
| **Credentials in the step's environment, read by wrangler there** | Every program the step runs, herald and npm among them, would hold them. |
| **`tree` replacing any file** | A file of the operator's would replace what the release attested, and the deploy would no longer be the release's. |

## Consequences

- A Worker or a Deno Deploy app deploys from an archive the Action verified,
  with a config doctor has checked, from a workflow of the operator's own.
- The Worker's deploy sets up Node 24 for the job's later steps too.
- A later step runs `herald` by its name, at the release the Action ran.

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): doctor's layers
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the Action, extended here
- [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md): the steps a pull request's job never takes
- [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md): the attestations the deploy verifies
- [ADR-0120](0120-a-release-is-checked-against-the-real-services-each-outcome-read-back-through-the-service-s-own-api.md): the live checks whose tools and Deno Deploy requests the deploy shares
- [ADR-0131](0131-a-release-ships-the-worker-s-archive-and-one-archive-of-it-built-with-the-models-feature.md): the Worker's archives
