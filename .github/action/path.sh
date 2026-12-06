#!/usr/bin/env bash
# Puts HERALD's directory on the job's PATH, so a later step runs `herald`,
# and writes its path and version as the step's `binary` and `version`
# outputs (ADR-0136); on Windows each path is written as Windows names it.
set -euo pipefail

: "${HERALD:?HERALD is the binary the Action fetched or built}"
said=$("$HERALD" --version)
binary="$HERALD"
directory=$(dirname "$HERALD")
if command -v cygpath > /dev/null; then
  binary=$(cygpath --windows "$binary")
  directory=$(cygpath --windows "$directory")
fi
echo "$directory" >> "$GITHUB_PATH"
{
  echo "binary=$binary"
  echo "version=${said#herald }"
} >> "$GITHUB_OUTPUT"
