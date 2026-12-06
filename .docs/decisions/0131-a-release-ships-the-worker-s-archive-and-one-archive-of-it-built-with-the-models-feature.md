# ADR-0131: A release ships the Worker's archive, and one archive of it built with the models feature

**Status:** Accepted; extends [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md); amends point 7 of [ADR-0057](0057-a-view-asks-a-model-only-what-its-rules-cannot-tell-and-keeps-every-answer.md)
**Date:** 2026-12-05

## Context

A release attaches the wasm module as an archive for Deno Deploy (ADR-0009,
ADR-0132), attested and given its SBOMs (ADR-0101). A Cloudflare Worker runs the same module behind
`deploy/worker/`, but no archive holds it, so a Worker is deployed from
herald's source and `deploy/build.sh`. A Worker is also the one host where a
model is asked through a binding of the host itself, Workers AI
(`kind = "workers-ai"`), and ADR-0057 point 7 leaves the `models` feature out
of every release artefact, so a Worker that asks one is always a build of
its own. `herald-wasm` has no `models` feature of its own to build it with.

## Decision

1. **`herald-wasm` has a `models` feature**, which turns on
   `herald-compose`'s. CI lints it and runs `herald-wasm`'s tests with it, as
   it does with `conformance`.
2. **A release attaches `herald-wasm-worker.tar.gz`**: `pkg/`, `worker/`
   and every module they import, laid out as `deploy/` is, as Deno's archive
   is. An archive holds no `herald.toml`: the
   operator's config, which the entry points import, is put beside them.
3. **A release attaches `herald-wasm-worker-models.tar.gz`**: the Worker's
   archive with a module built with the `models` feature
   (`deploy/build.sh deploy/pkg-models models`), held as `pkg/`. It is the
   one release artefact with the feature; every other stays without it.
4. **Both are release files like the rest**: built with `cargo auditable`
   in the reusable build workflow, each with its SPDX and CycloneDX SBOMs,
   its provenance and SBOM attestations, a line in `SHA256SUMS`, and every
   verification SECURITY.md documents run against them before the release
   is published.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The Worker takes `pkg/` from the Deno archive** | The operator assembles two directories by hand, and the archive's attestation then covers files laid out as no release shipped them. |
| **The `models` feature in every artefact** | Every host would carry code that reaches models, where ADR-0057 keeps it to a build that asks for it. |
| **The feature and CI only; operators build** | The one deployment that may ask a model would never run an attested build. |

## Consequences

- A Worker deploys from an attested archive, with a model or without.
- Two more release files, each with its SBOMs and attestations.

## Related

- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): the wasm build and its archives
- [ADR-0057](0057-a-view-asks-a-model-only-what-its-rules-cannot-tell-and-keeps-every-answer.md): the models feature, kept out of every other artefact
- [ADR-0101](0101-every-release-file-carries-a-github-attestation-and-an-sbom-built-and-attested-in-a-reusable-workflow.md): attestations and SBOMs
