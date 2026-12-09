#!/usr/bin/env bash
# Downloads RELEASE's binary for the runner, checked and verified as
# verified.sh does before it is extracted (ADR-0009, ADR-0101), into a
# directory of its own under RUNNER_TEMP, so each use of the Action in a job
# keeps its own binary, and writes its path as the step's `binary` output.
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
directory=$(mktemp -d "$RUNNER_TEMP/herald.XXXXXX")
bash "$(dirname "${BASH_SOURCE[0]}")/verified.sh" "$archive" "$directory" "$directory"
binary="$directory/herald"
if [[ "$RUNNER_OS" == Windows ]]; then
  binary="$binary.exe"
fi
echo "binary=$binary" >> "$GITHUB_OUTPUT"
echo "herald $RELEASE, checked against the release's SHA256SUMS and its attested provenance."
