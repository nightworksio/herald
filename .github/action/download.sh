#!/usr/bin/env bash
# Downloads RELEASE's binary for the runner (ADR-0009, ADR-0101), checks it
# against the release's SHA256SUMS and verifies it was attested by herald's
# reusable build workflow for the release's tag and, where COMMIT names the
# commit the Action is pinned to, for that commit; only then is it
# extracted, and its path written as the step's `binary` output.
set -euo pipefail

refuse() {
  local message="$1"
  echo "::error::$message"
  exit 1
}

case "$RUNNER_OS/$RUNNER_ARCH" in
  Linux/X64) archive=herald-x86_64-unknown-linux-musl.tar.gz ;;
  Linux/ARM64) archive=herald-aarch64-unknown-linux-musl.tar.gz ;;
  macOS/X64) archive=herald-x86_64-apple-darwin.tar.gz ;;
  macOS/ARM64) archive=herald-aarch64-apple-darwin.tar.gz ;;
  Windows/X64) archive=herald-x86_64-pc-windows-msvc.zip ;;
  Windows/ARM64) archive=herald-aarch64-pc-windows-msvc.zip ;;
  *) refuse "herald has no binary for $RUNNER_OS on $RUNNER_ARCH" ;;
esac
directory="$RUNNER_TEMP/herald"
mkdir -p "$directory"
gh release download "$RELEASE" --repo "$ACTION_REPOSITORY" \
  --pattern "$archive" --pattern SHA256SUMS --dir "$directory"
cd "$directory"
listed=$(awk -v name="$archive" '$2 == name || $2 == "*" name { print $1 }' SHA256SUMS)
if command -v sha256sum > /dev/null; then
  downloaded=$(sha256sum < "$archive" | cut -d ' ' -f 1)
else
  downloaded=$(shasum --algorithm 256 < "$archive" | cut -d ' ' -f 1)
fi
if [[ -z "$listed" || "$downloaded" != "$listed" ]]; then
  refuse "$archive's SHA-256 is $downloaded, and SHA256SUMS lists ${listed:-none}"
fi
source=(--source-ref "refs/tags/$RELEASE")
if [[ -n "${COMMIT:-}" ]]; then
  source+=(--source-digest "$COMMIT")
fi
gh attestation verify "$archive" --repo "$ACTION_REPOSITORY" \
  --signer-workflow "$ACTION_REPOSITORY/.github/workflows/release-build.yml" \
  "${source[@]}" --deny-self-hosted-runners
tar -xf "$archive"
binary="$directory/herald"
if [[ "$RUNNER_OS" == Windows ]]; then
  binary="$binary.exe"
fi
echo "binary=$binary" >> "$GITHUB_OUTPUT"
echo "herald $RELEASE, checked against the release's SHA256SUMS and its attested provenance."
