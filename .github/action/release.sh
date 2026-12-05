#!/usr/bin/env bash
# The release whose binary the Action runs (ADR-0009, ADR-0012), written as
# the step's `release` output: RELEASE where given, or else the ref the
# Action is called at, ACTION_REF. A version names itself; a line such as
# v0.1 names its newest release; latest names the release GitHub marks
# latest. Drafts and pre-releases never stand for a line or for latest.
# Any other ref is built from source, and `release` is empty.
set -euo pipefail

version='^v[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.-]+)?$'
line='^v[0-9]+(\.[0-9]+)?$'

refuse() {
  local message="$1"
  echo "::error::$message"
  exit 1
}

newest_on() {
  local asked="$1"
  gh api --paginate "repos/$ACTION_REPOSITORY/releases?per_page=100" \
    --jq '.[] | select(.draft or .prerelease | not) | .tag_name' \
    | jq -R -s -r --arg line "$asked." '[split("\n")[]
        | select(test("^v[0-9]+\\.[0-9]+\\.[0-9]+$") and startswith($line))]
      | sort_by(ltrimstr("v") | split(".") | map(tonumber)) | last // empty'
}

RELEASE="${RELEASE:-}"
ACTION_REF="${ACTION_REF:-}"
if [[ -n "$RELEASE" && ! "$RELEASE" =~ $version && ! "$RELEASE" =~ $line && "$RELEASE" != latest ]]; then
  refuse "herald's release input names a release such as v0.1.0, a line such as v0.1, or latest"
fi
asked="${RELEASE:-$ACTION_REF}"
release=""
if [[ "$asked" =~ $version ]]; then
  release="$asked"
elif [[ "$asked" =~ $line ]]; then
  release=$(newest_on "$asked")
  if [[ -z "$release" ]]; then
    refuse "herald has no release on the line $asked"
  fi
  echo "herald's line $asked is at $release."
elif [[ -n "$RELEASE" ]]; then
  release=$(gh api "repos/$ACTION_REPOSITORY/releases/latest" --jq .tag_name)
  if [[ ! "$release" =~ $version ]]; then
    refuse "herald's latest release is not a release such as v0.1.0"
  fi
  echo "herald's latest release is $release."
fi
echo "release=$release" >> "$GITHUB_OUTPUT"
