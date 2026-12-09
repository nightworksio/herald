#!/usr/bin/env bash
# Fails unless TAG is a tag object signed by a key .github/allowed_signers
# names as origin/DEFAULT_BRANCH holds it, never as the tag holds it, on a
# commit on DEFAULT_BRANCH, and on COMMIT where it is given (ADR-0012). The
# checkout holds every tag and branch; a repository without the file releases
# and announces nothing.
set -euo pipefail

: "${TAG:?TAG names the release tag}"
: "${DEFAULT_BRANCH:?DEFAULT_BRANCH names the branch whose allowed_signers sign a release}"

signers="${RUNNER_TEMP}/allowed_signers"
if ! git show "origin/${DEFAULT_BRANCH}:.github/allowed_signers" > "${signers}" 2> /dev/null || [[ ! -s "${signers}" ]]; then
  echo "::error::${DEFAULT_BRANCH} has no .github/allowed_signers, so no tag can be verified and nothing is released."
  exit 1
fi
if [[ "$(git cat-file -t "refs/tags/${TAG}")" != "tag" ]]; then
  echo "::error::${TAG} is a lightweight tag; a release tag is signed: git tag -s ${TAG}."
  exit 1
fi
git -c gpg.ssh.allowedSignersFile="${signers}" verify-tag "${TAG}"
commit="$(git rev-parse "refs/tags/${TAG}^{commit}")"
if [[ -n "${COMMIT:-}" && "${commit}" != "${COMMIT}" ]]; then
  echo "::error::${TAG} is at ${commit}, not at ${COMMIT}, the commit its push named."
  exit 1
fi
if ! git merge-base --is-ancestor "${commit}" "origin/${DEFAULT_BRANCH}"; then
  echo "::error::${TAG} points at a commit that is not on ${DEFAULT_BRANCH}."
  exit 1
fi
echo "${TAG} is signed by a key ${DEFAULT_BRANCH}'s .github/allowed_signers names, at ${commit} on ${DEFAULT_BRANCH}."
