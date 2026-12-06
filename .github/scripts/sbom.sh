#!/usr/bin/env bash
# Writes the SPDX and CycloneDX SBOMs of one release FILE in DIST into SBOMS,
# as STEM.spdx.json and STEM.cdx.json (ADR-0101), from the audit data cargo
# auditable embedded in the binary or wasm module MEMBER names inside it, or
# in FILE itself where MEMBER is empty.
# syft reads a binary's; sbom.py reads a wasm module's or component's, and
# syft converts its CycloneDX to SPDX. Each SBOM must list the crate CRATE and
# what it is built from, and, given the release TAG, CRATE at TAG's version.
set -euo pipefail

: "${DIST:?DIST holds the release files}"
: "${FILE:?FILE names the release file}"
: "${STEM:?STEM names the SBOMs: the file name without its extension}"
: "${CRATE:?CRATE names the crate the file is built from}"
: "${SBOMS:?SBOMS is where the SBOMs are written}"
here="$(cd "$(dirname "$0")" && pwd)"
subject="${DIST}/${FILE}"
if [[ -n "${MEMBER:-}" ]]; then
  unpacked="$(mktemp -d "${PWD}/unpacked.XXXXXX")"
  case "${FILE}" in
    *.zip) unzip -q -o "${subject}" "${MEMBER}" -d "${unpacked}" ;;
    *.tar.gz) tar -xzf "${subject}" -C "${unpacked}" "${MEMBER}" ;;
    *) echo "sbom.sh unpacks a .tar.gz or a .zip, not ${FILE}" >&2; exit 2 ;;
  esac
  subject="${unpacked}/${MEMBER}"
fi
mkdir -p "${SBOMS}"
spdx="${SBOMS}/${STEM}.spdx.json"
cdx="${SBOMS}/${STEM}.cdx.json"
if [[ "${subject}" == *.wasm ]]; then
  WASM="${subject}" python3 "${here}/sbom.py" cyclonedx > "${cdx}"
  syft convert "${cdx}" --output "spdx-json=${spdx}"
else
  syft scan "file:${subject}" --output "spdx-json=${spdx}" --output "cyclonedx-json=${cdx}"
fi
SBOM="${spdx}" python3 "${here}/sbom.py" check
SBOM="${cdx}" python3 "${here}/sbom.py" check
