# ADR-0101: Every release file carries a GitHub attestation and an SBOM, built and attested in a reusable workflow

**Status:** Accepted; its SBOM check extended to the tag's version by [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md); decision 4's rehearsal extended to a run dispatched on a branch by [ADR-0144](0144-herald-s-tls-takes-aws-lc-s-cryptography-and-offers-the-post-quantum-hybrid-x25519mlkem768-first.md)
**Date:** 2026-11-27

## Context

The release workflow builds six targets, signs the server image, the
`wasi:http` component, its Spin build and the Helm chart with cosign,
gives them build provenance attestations, gives the server image an SPDX
SBOM, and attests the archives and `SHA256SUMS` (ADR-0009, ADR-0012). The
binaries and components have no SBOM; no attestation bundle is a release
asset; build and attestation run in the release workflow itself.
GitHub's attestations alone are SLSA v1.0 Build Level 2; a reusable
workflow that builds and attests reaches Level 3, and verification then
names the reusable workflow as the signer with `--signer-workflow`
(<https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/increase-security-rating>).
`actions/attest` writes Sigstore bundles and outputs `bundle-path`
(<https://github.com/actions/attest>). Scorecard's Signed-Releases check
reads release asset names such as `*.sigstore.json`
(<https://github.com/ossf/scorecard/blob/main/docs/checks.md#signed-releases>).

## Decision

1. **One signing system for files: GitHub's attestations.** Each
   attestation's bundle is attached to the release as
   `<asset>.sigstore.json`, so a file can be checked offline and with
   cosign as well as with `gh attestation verify`. An SBOM attestation's
   bundle is named for the SBOM whose content it signs,
   `herald-<target>.spdx.json.sigstore.json` and
   `herald-<target>.cdx.json.sigstore.json`. cosign keeps signing the OCI
   artifacts.
2. **An SBOM for everything shipped.** Each binary and component is built
   with `cargo auditable`; per target an SPDX JSON and a CycloneDX JSON,
   named `herald-<target>.spdx.json` and `herald-<target>.cdx.json`, are
   attached and attested against their archive. The image keeps its SPDX
   attestation and gains a CycloneDX one. syft writes a binary's SBOMs from
   the audit data `cargo auditable` embeds; syft reads none from wasm, so
   `.github/scripts/sbom.py` reads it from the wasm module and the
   components, writes their CycloneDX, and `syft convert` writes their
   SPDX. An SBOM that does not list its crate and what it is built from
   fails the build.
3. **`actions/attest`** replaces `actions/attest-build-provenance` and
   `actions/attest-sbom`.
4. **Build Level 3.** Build and attestation run in a reusable workflow the
   release workflow calls; the release steps that follow cannot reach the
   signing. Every verification command names that reusable workflow as
   the signer, and pins the release's tag. A rehearsal workflow calls it without publishing on
   each pull request that changes how a release is built and weekly: every
   file and SBOM is built and checked, and nothing is attested, pushed or
   signed.
5. **Verification runs in the release.** The `publish` job runs each
   documented command, online and offline, against the release's own
   outputs before `gh release create`, so a broken verification path
   fails the release. The commands are read from SECURITY.md's section on
   verifying a release, so the commands documented are the commands run;
   `deploy/README.md` points there and holds none of its own.
6. **This extends** ADR-0009's signed outputs and ADR-0007's signed supply
   chain.

## Alternatives

| Option | Why not |
|--------|---------|
| **A cosign signature on every file as well** | Two signing systems for one file, and two verification paths to keep working. |
| **Level 2 for the first release** | No release exists to keep compatible; moving the build later changes every verification identity after users rely on them. |

## Consequences

- Release immutability, a `v*` tag ruleset, the `release` environment's
  protection and making the packages public are repository and
  organization settings, set by the maintainer before or after the first
  release.
- A verifier names the reusable workflow as the signer.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): the supply chain
- [ADR-0009](0009-herald-ships-as-binaries-an-action-an-image-and-a-wasm-build.md): what herald ships
- [ADR-0012](0012-a-release-is-drafted-by-the-bot-signed-by-the-maintainer-and-published-after-the-full-gate.md): the release
- [ADR-0113](0113-a-release-s-pull-request-writes-its-version-into-the-tree-and-a-release-refuses-a-file-that-names-another.md): each SBOM lists its crate at the tag's version
