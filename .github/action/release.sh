#!/usr/bin/env bash
# The release whose binary the Action runs (ADR-0009, ADR-0012), written as
# the step's `release` output: RELEASE where given, or else the ref the
# Action is called at, ACTION_REF. A version names itself; a line such as
# v0.1 names its newest release; latest names the release GitHub marks
# latest. Drafts and pre-releases never stand for a line or for latest. A
# commit names the release whose tag is on it, the newest where several
# are, so a pin moved to another release's commit runs that release; the
# commit is then the step's `commit` output, which the binary's attestation
# must name. Any other ref, and a commit no release is on, is built from
# source, and `release` is empty; a deploy, which deploys a release's
# archive (ADR-0136), is then refused.
set -euo pipefail

version='^v[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.-]+)?$'
line='^v[0-9]+(\.[0-9]+)?$'
commit='^[0-9a-f]{40}$'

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

released_at() {
  local pinned="$1" tagged released tag
  tagged=$(gh api --paginate "repos/$ACTION_REPOSITORY/tags?per_page=100" \
    --jq ".[] | select(.commit.sha == \"$pinned\") | .name") || return
  released=$(gh api --paginate "repos/$ACTION_REPOSITORY/releases?per_page=100" \
    --jq '.[] | select(.draft | not) | .tag_name') || return
  while IFS= read -r tag; do
    if [[ "$tag" =~ $version ]] && grep -qxF -- "$tag" <<< "$tagged"; then
      printf '%s' "$tag"
      return
    fi
  done <<< "$released"
}

RELEASE="${RELEASE:-}"
ACTION_REF="${ACTION_REF:-}"
if [[ -n "$RELEASE" && ! "$RELEASE" =~ $version && ! "$RELEASE" =~ $line && "$RELEASE" != latest ]]; then
  refuse "herald's release input names a release such as v0.1.0, a line such as v0.1, or latest"
fi
asked="${RELEASE:-$ACTION_REF}"
release=""
pinned=""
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
elif [[ "$asked" =~ $commit ]]; then
  release=$(released_at "$asked")
  if [[ -n "$release" ]]; then
    pinned="$asked"
    echo "herald's commit $asked is the release $release."
  fi
fi
if [[ -z "$release" && "${COMMAND:-}" == deploy ]]; then
  refuse "herald's deploy command deploys a release's archive: call the Action at a release's tag or commit, or name one with the release input"
fi
{
  echo "release=$release"
  echo "commit=$pinned"
} >> "$GITHUB_OUTPUT"
