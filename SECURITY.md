# Security policy

## Reporting a vulnerability

Report it privately, through GitHub:
[Report a vulnerability](https://github.com/nightworksio/herald/security/advisories/new)
on this repository's *Security* tab. Where you cannot use GitHub, email
<info@nightworks.io>.

Do not open a public issue or pull request for a vulnerability.

## What happens next

- Your report is acknowledged within three working days.
- A fix is published as a GitHub security advisory, with a CVE.

## Supported versions

The latest minor release of the current major version gets security fixes.
Once a new major version is released, the previous major's last minor gets
security fixes for six months.

No version is tagged yet; the first release is 0.1.0. Until it is tagged, a
fix lands on `main`, and a project that pins herald by commit takes it by
moving its pin.

## How `main` is protected

herald has one maintainer, so no change waits on a second person's review:
`main` requires no approving review, and the owner accepts the two OpenSSF
Scorecard alerts that follow from it, Branch-Protection's missing approver and
Code-Review. What guards `main` instead:

- a commit reaches it only once every required check passes on it, among
  them the tests, line coverage, mutation testing, fuzzing, CodeQL,
  `cargo deny`, `cargo audit`, zizmor, gitleaks and SonarCloud;
- every commit on it is signed, and its history is linear: a pull request
  lands as one squashed commit;
- it cannot be force-pushed or deleted;
- a release tag, `v*.*.*`, is created by an administrator alone and is never
  moved or deleted.

The rules on `main` do not bind the repository's administrators; the rule that
a release tag is never moved or deleted binds everyone.

## Verifying a release

Every release file is built and attested by herald's reusable build
workflow, `.github/workflows/release-build.yml`, which the release workflow
calls for a release tag (SLSA Build Level 3). Each archive and WebAssembly
component, and `SHA256SUMS`, carries a provenance attestation, attached
beside it as `<file>.sigstore.json`. Each archive and component also carries
an SPDX and a CycloneDX SBOM, `herald-<name>.spdx.json` and
`herald-<name>.cdx.json`, each attested against it, their attestations
attached as `herald-<name>.spdx.json.sigstore.json` and
`herald-<name>.cdx.json.sigstore.json`. The release runs every command below
on its own files before it is published.

Here `<version>` is the release, such as `0.1.0`; `<file>` is an archive, a
component or `SHA256SUMS`; and `<archive>` is an archive or a component. Check
a file's provenance with the GitHub CLI, pinning the signing workflow and the
tag:

```sh
gh attestation verify <file> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --deny-self-hosted-runners
```

Offline, against the attached bundle and a trusted root fetched once:

```sh
gh attestation trusted-root > trusted_root.jsonl
```

```sh
gh attestation verify <file> --bundle <file>.sigstore.json \
  --custom-trusted-root trusted_root.jsonl --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --deny-self-hosted-runners
```

With cosign, against the same bundle:

```sh
cosign verify-blob-attestation <file> --bundle <file>.sigstore.json --type slsaprovenance1 \
  --certificate-identity-regexp '^https://github\.com/nightworksio/herald/\.github/workflows/release-build\.yml@' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-github-workflow-repository nightworksio/herald \
  --certificate-github-workflow-ref refs/tags/v<version>
```

An archive's SBOMs, by their predicate types:

```sh
gh attestation verify <archive> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --predicate-type https://spdx.dev/Document/v2.3
gh attestation verify <archive> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --predicate-type https://cyclonedx.org/bom
```

The image, the components on GHCR and the Helm chart are signed keylessly
with cosign by the same workflow, and attested too. Here `<package>` is
`herald`, `herald-component`, `herald-component-spin`,
`herald-component-spin-postgres`, `herald-pieces-writer` or `charts/herald`:

```sh
cosign verify ghcr.io/nightworksio/<package>:<version> \
  --certificate-identity-regexp '^https://github\.com/nightworksio/herald/\.github/workflows/release-build\.yml@' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-github-workflow-repository nightworksio/herald \
  --certificate-github-workflow-ref refs/tags/v<version>
gh attestation verify oci://ghcr.io/nightworksio/<package>:<version> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --deny-self-hosted-runners
```

The image's SBOMs:

```sh
gh attestation verify oci://ghcr.io/nightworksio/herald:<version> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --predicate-type https://spdx.dev/Document/v2.3
gh attestation verify oci://ghcr.io/nightworksio/herald:<version> --repo nightworksio/herald \
  --signer-workflow nightworksio/herald/.github/workflows/release-build.yml \
  --source-ref refs/tags/v<version> --predicate-type https://cyclonedx.org/bom
```

herald's Action verifies the archive it downloads before it runs it.

## Scope

What herald may do at each platform, the hosts it calls and the records it
keeps are listed in [`.docs/security.md`](.docs/security.md), generated from
the code; `herald doctor --permissions` lists what one config needs.

In scope is what this repository ships:

- the `herald` CLI and every crate in this workspace;
- the GitHub Action, `action.yml`;
- the serverless drivers, the container image and the templates in `deploy/`;
- herald's handling of the secrets it is given: a token or key that reaches a
  log, an error, a dry run, a template or another host than its
  destination's;
- herald's verification of inbound requests: a forged webhook, interaction,
  application-service transaction or ActivityPub activity that herald
  accepts;
- the never-twice guarantee, where a crafted input makes herald post as a
  project somewhere its config does not route to.

A vulnerability in Discord, Matrix, Slack, a Fediverse server or a dependency
belongs to that project. Where herald's use of it is what makes it
exploitable, report it here.
