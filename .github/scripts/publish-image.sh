#!/usr/bin/env bash
# Pushes one of herald's GHCR artefacts for the release TAG and signs it with
# cosign: `server`, the multi-arch image of the musl archives in archives/;
# `component`, the wasi:http component, its Spin build, its build for a Spin
# host with neither SQLite nor models and the pieces writer in dist/; `chart`,
# the Helm chart. Each digest, and the server's SPDX and CycloneDX SBOMs, is
# written to GITHUB_OUTPUT. A prerelease takes its own version's tag alone; a
# release also moves its minor and major tags. With DRY_RUN=true it builds the
# image and packages the chart, and pushes and signs nothing.
set -euo pipefail

: "${REGISTRY:?REGISTRY names the registry and owner, such as ghcr.io/nightworksio}"
: "${TAG:?TAG names the release tag, such as v0.1.0}"
version="${TAG#v}"
tags=("${version}")
if [[ "${PRERELEASE:-false}" != "true" ]]; then
  tags+=("${version%.*}" "${version%%.*}")
fi

dry() {
  [[ "${DRY_RUN:-false}" == "true" ]]
}

digest_of() {
  local reference="$1"
  docker buildx imagetools inspect --format '{{json .Manifest}}' "${reference}" | jq -r .digest
}

artefact="${1:?usage: publish-image.sh <server|component|chart>}"
case "${artefact}" in
  server)
    : "${COMMIT:?COMMIT is the verified commit}"
    for arch in amd64:x86_64 arm64:aarch64; do
      mkdir -p "dist/${arch%%:*}"
      tar -xzf "archives/herald-${arch#*:}-unknown-linux-musl.tar.gz" -C "dist/${arch%%:*}" herald
    done
    named=()
    for tag in "${tags[@]}"; do named+=(--tag "${REGISTRY}/herald:${tag}"); done
    pushed=(--push)
    if dry; then pushed=(); fi
    docker buildx create --use --name herald-release >/dev/null
    docker buildx build --platform linux/amd64,linux/arm64 --file Containerfile \
      --label "org.opencontainers.image.version=${version}" \
      --label "org.opencontainers.image.revision=${COMMIT}" \
      --provenance=false --sbom=false \
      --metadata-file "${RUNNER_TEMP}/server.json" "${pushed[@]}" "${named[@]}" .
    if dry; then exit 0; fi
    digest="$(jq -r '."containerimage.digest"' "${RUNNER_TEMP}/server.json")"
    spdx="${RUNNER_TEMP}/herald.spdx.json"
    cdx="${RUNNER_TEMP}/herald.cdx.json"
    syft scan "registry:${REGISTRY}/herald@${digest}" --output "spdx-json=${spdx}" --output "cyclonedx-json=${cdx}"
    cosign sign --yes "${REGISTRY}/herald@${digest}"
    printf 'digest=%s\nspdx=%s\ncdx=%s\n' "${digest}" "${spdx}" "${cdx}" >> "${GITHUB_OUTPUT}"
    ;;
  component)
    for variant in component component-spin component-spin-postgres pieces-writer; do
      [[ -s "dist/herald-${variant}.wasm" ]] || { echo "dist/herald-${variant}.wasm is missing" >&2; exit 1; }
      if dry; then continue; fi
      for tag in "${tags[@]}"; do
        wkg oci push "${REGISTRY}/herald-${variant}:${tag}" "dist/herald-${variant}.wasm"
      done
      digest="$(digest_of "${REGISTRY}/herald-${variant}:${version}")"
      cosign sign --yes "${REGISTRY}/herald-${variant}@${digest}"
      printf '%s=%s\n' "${variant//-/_}" "${digest}" >> "${GITHUB_OUTPUT}"
    done
    ;;
  chart)
    helm package deploy/helm/herald --version "${version}" --app-version "${version}" --destination "${RUNNER_TEMP}"
    if dry; then exit 0; fi
    helm push "${RUNNER_TEMP}/herald-${version}.tgz" "oci://${REGISTRY}/charts"
    digest="$(digest_of "${REGISTRY}/charts/herald:${version}")"
    cosign sign --yes "${REGISTRY}/charts/herald@${digest}"
    printf 'digest=%s\n' "${digest}" >> "${GITHUB_OUTPUT}"
    ;;
  *)
    echo "publish-image.sh knows server, component and chart" >&2
    exit 2
    ;;
esac
