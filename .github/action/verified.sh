#!/usr/bin/env bash
# Downloads the release file ARCHIVE of RELEASE into the directory DOWNLOADS
# (ADR-0009, ADR-0101), checks it against the release's SHA256SUMS and
# verifies it was attested by herald's reusable build workflow for the
# release's tag and, where COMMIT names the commit the Action is pinned to,
# for that commit; only then is it extracted into the directory INTO.
set -euo pipefail

refuse() {
  local message="$1"
  echo "::error::$message"
  exit 1
}

archive="$1"
downloads="$2"
into="$3"
mkdir -p "$downloads" "$into"
gh release download "$RELEASE" --repo "$ACTION_REPOSITORY" \
  --pattern "$archive" --pattern SHA256SUMS --dir "$downloads"
listed=$(awk -v name="$archive" '$2 == name || $2 == "*" name { print $1 }' "$downloads/SHA256SUMS")
if command -v sha256sum > /dev/null; then
  downloaded=$(sha256sum < "$downloads/$archive" | cut -d ' ' -f 1)
else
  downloaded=$(shasum --algorithm 256 < "$downloads/$archive" | cut -d ' ' -f 1)
fi
if [[ -z "$listed" || "$downloaded" != "$listed" ]]; then
  refuse "$archive's SHA-256 is $downloaded, and SHA256SUMS lists ${listed:-none}"
fi
source=(--source-ref "refs/tags/$RELEASE")
if [[ -n "${COMMIT:-}" ]]; then
  source+=(--source-digest "$COMMIT")
fi
gh attestation verify "$downloads/$archive" --repo "$ACTION_REPOSITORY" \
  --signer-workflow "$ACTION_REPOSITORY/.github/workflows/release-build.yml" \
  "${source[@]}" --deny-self-hosted-runners
tar -xf "$downloads/$archive" -C "$into"
