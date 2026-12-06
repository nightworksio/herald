# ADR-0120: A release is checked against the real services, each outcome read back through the service's own API

**Status:** Accepted; supersedes in part [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decision 3, whose coverage exclusions it widens, and its "Live destination calls in CI" alternative; decision 1's seeded records amended in place on 2026-12-06
**Date:** 2026-12-05

## Context

CI tests herald against recorded fixtures and local runtimes
([ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decisions
6 and 7). A fixture holds what the platform answered when it was recorded,
and a local runtime is not the platform. Neither shows that a released
binary posts, threads, pins, edits and withdraws on the real service, that a
mail arrives threaded and without its blind copies named, or that a Worker
deploys and answers.

The release review of 2026-12-01 listed what had never been run against a
real service, as a checklist for a person. A checklist is run when someone
remembers to, and its outcome is what that person saw.

## Decision

1. **The live checks are a crate.** `herald-live` holds one module per
   service. Each check runs a herald binary against the real service and
   reads the outcome back through the service's own API: the message
   exists with the right content, the thread holds the further parts, the
   pin is set, the edit is applied, the mail arrived with no `Bcc` header.
   Each cleans up what it made, whatever it found, where the service lets
   it: no app may delete a Teams Workflows webhook's post. Where only many
   records reach a path, such as a GitLab branch store's second page, the
   check seeds them in herald's record format, which the crate writes with
   code of its own, so a release reading records an earlier herald wrote
   is checked too.

2. **A check without its credentials is skipped.** Each check names the
   variables it needs. Where any is unset or empty, it is reported as
   skipped, ignored under `cargo test`, and the run's summary names what it
   misses. A check never runs halfway for want of a credential.

3. **The binary under test is a release's.** `live.yml` downloads the
   release's Linux binaries, its Deno wasm archive and its Spin component,
   and verifies each with `gh attestation verify` against
   `release-build.yml` at the release's tag
   ([ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md)).
   The hosts are deployed from the tag's `deploy/` tree with the release's
   wasm module, binary or component. The Action is run from the tag's
   `action.yml` on Linux, macOS and Windows, x64 and arm64, and the binary
   it ran must name the release's version.

4. **They run weekly and by hand, in the `live` environment.** `live.yml`
   runs every Monday and by `workflow_dispatch`, which may name the checks
   to run and the release to check. The credentials are the `live`
   environment's secrets and variables, which only runs from `main` reach,
   handed to the checks by name; a unit test keeps that list and the
   checks' needs in step. One run at a time, so what a check reads back is
   its own.

5. **They are outside the gate.** The live checks fail on the service's
   outages and rate limits, which no pull request caused:
   - ci.yml's tests run the crate's unit tests and filter out its `live`
     binary;
   - coverage and the MSRV job exclude the crate;
   - `.cargo/mutants.toml` excludes it;
   - the crate is Tooling
     ([ADR-0001](0001-a-sans-io-core-behind-ports.md)): it runs herald as a subprocess and
     links no herald crate.

6. **What a check cannot judge is left to a person, and listed.** A render
   on a phone, a notification pill, and a press a person makes in their own
   client are not faked. The crate's README lists them.

## Alternatives

| Option | Why it lost |
|--------|-------------|
| **Checking the binary built from the workspace** | It is not the bytes users run. The `v0.1.0` release names its version `0.0.0`, which only the released binary shows. |
| **Live checks in every pull request** | A pull request would fail on a platform's outage it did not cause, and every contributor's run would need the credentials. |
| **A checklist for a person** | It runs when someone remembers to, and its outcome is what they saw. A check reads the outcome back and runs every week. |
| **Failing a check without its credentials** | Every check would fail until every account exists. A skipped check names what it misses, and runs once its credentials are set. |

## Consequences

**A release is known to work where it runs**, for every service whose
credentials the `live` environment holds.

**Each check is unverified until its first green run** with real
credentials.

**The checks post in real places.** Their names carry a stamp of their own,
and they delete what they made, save a Teams Workflows webhook's post.

## Related

- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the gate the live checks stay outside
- [ADR-0010](0010-herald-announces-itself-with-itself.md): herald's Action in its own CI
- [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md): the attestation the checks verify
