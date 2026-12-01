#!/usr/bin/env bash
# Installs one CI tool into ~/.cargo/bin from its release, pinned by version and
# by the SHA-256 of the asset. Where a release lists checksums, the pin is the
# one it lists; where it lists none, the one this repository first downloaded.
set -euo pipefail

tool="${1:?usage: install-tool.sh <cargo-nextest|cargo-llvm-cov|cargo-deny|cargo-audit|cargo-auditable|cargo-mutants|cargo-fuzz|gitleaks|cosign|syft|wkg|kind|kubectl|helm|kubeconform|wasm-bindgen|wasm-bindgen-test-runner|deno|bun|wasmtime|viceroy|spin>}"

case "$tool" in
  cargo-nextest)
    version="0.9.152"
    url="https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${version}/cargo-nextest-${version}-x86_64-unknown-linux-gnu.tar.gz"
    sha256="d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a"
    member="cargo-nextest"
    ;;
  cargo-llvm-cov)
    version="0.9.2"
    url="https://github.com/taiki-e/cargo-llvm-cov/releases/download/v${version}/cargo-llvm-cov-x86_64-unknown-linux-gnu.tar.gz"
    sha256="1e0ed5c64f11e9217f7b9d7c776b3125eab26f27d49313919c909881a2fc7cff"
    member="cargo-llvm-cov"
    ;;
  cargo-deny)
    version="0.22.0"
    url="https://github.com/EmbarkStudios/cargo-deny/releases/download/${version}/cargo-deny-${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="98c56e6a408bfa5c3c60744b6015aaa6aa08f743fdeb88386d06fca035bb1786"
    member="cargo-deny-${version}-x86_64-unknown-linux-musl/cargo-deny"
    ;;
  cargo-audit)
    version="0.23.0"
    url="https://github.com/rustsec/rustsec/releases/download/cargo-audit%2Fv${version}/cargo-audit-x86_64-unknown-linux-gnu-v${version}.tgz"
    sha256="b77993532b253fcbf550996d7716465ec3d734d4e74e7f87bfb65a19add0fb59"
    member="cargo-audit-x86_64-unknown-linux-gnu-v${version}/cargo-audit"
    ;;
  cargo-auditable)
    version="0.7.7"
    ext="tar.xz"
    case "${RUNNER_OS:-Linux}/${RUNNER_ARCH:-X64}" in
      Linux/X64) platform="x86_64-unknown-linux-gnu" sha256="4c8d3b08c3c34e9f2333367224dbbfb4aab68067698b43de59fe19aded3416dd" ;;
      Linux/ARM64) platform="aarch64-unknown-linux-gnu" sha256="bcb2d46002a8dd8e94d0d669cb39d38c9651db2ae5d1f3f1f1bab516ee1e212c" ;;
      macOS/X64) platform="x86_64-apple-darwin" sha256="4b87f06ea13d32466bbc68b1f5715ac11753a052d9935245380bddce8a3f0e50" ;;
      macOS/ARM64) platform="aarch64-apple-darwin" sha256="a66ad6392861ca1abfe0b02b522622d91edf63e5d7b60f4d3088b5c23d240c72" ;;
      Windows/X64) platform="x86_64-pc-windows-msvc" ext="zip" sha256="717ba2d3ed7997c501e9987ee7c94bebf9d7219b18b185a03009420ec7029c7d" ;;
      Windows/ARM64) platform="aarch64-pc-windows-msvc" ext="zip" sha256="ad827b9c8e94de85930ba32a52d5ab5873e7b54148b4e415279b8d5f3f9eb917" ;;
      *) echo "no ${tool} pin for ${RUNNER_OS}/${RUNNER_ARCH}" >&2; exit 2 ;;
    esac
    url="https://github.com/rust-secure-code/cargo-auditable/releases/download/v${version}/cargo-auditable-${platform}.${ext}"
    member="cargo-auditable-${platform}/cargo-auditable"
    [[ "${ext}" == zip ]] && member="cargo-auditable.exe"
    ;;
  cargo-mutants)
    version="27.1.0"
    url="https://github.com/sourcefrog/cargo-mutants/releases/download/v${version}/cargo-mutants-x86_64-unknown-linux-gnu.tar.gz"
    sha256="dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e"
    member="cargo-mutants"
    ;;
  cargo-fuzz)
    version="0.13.2"
    url="https://github.com/rust-fuzz/cargo-fuzz/releases/download/${version}/cargo-fuzz-${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="b5b704018b63e0f151c17a057ac53b5111e1db545d1b9f72fee79f08a545931c"
    member="cargo-fuzz"
    ;;
  wasm-bindgen | wasm-bindgen-test-runner)
    version="0.2.130"
    url="https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${version}/wasm-bindgen-${version}-x86_64-unknown-linux-musl.tar.gz"
    sha256="9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f"
    member="wasm-bindgen-${version}-x86_64-unknown-linux-musl/${tool}"
    ;;
  deno)
    version="2.9.8"
    url="https://github.com/denoland/deno/releases/download/v${version}/deno-x86_64-unknown-linux-gnu.zip"
    sha256="e890975bc2549807bbcc0b584ffafda72cc7c93349dd99c80483dd784f6c4609"
    member="deno"
    ;;
  bun)
    version="1.4.5"
    url="https://github.com/oven-sh/bun/releases/download/bun-v${version}/bun-linux-x64.zip"
    sha256="94559b3b528995a49452f9f2404cec74f2efd7d06e0a000a8cd214b02c3666eb"
    member="bun-linux-x64/bun"
    ;;
  wasmtime)
    version="51.0.0"
    url="https://github.com/bytecodealliance/wasmtime/releases/download/v${version}/wasmtime-v${version}-x86_64-linux.tar.xz"
    sha256="a18020674fac4107f329bc9ed720ea9c88e4b30a61e8a527787bcce051123d32"
    member="wasmtime-v${version}-x86_64-linux/wasmtime"
    ;;
  viceroy)
    version="0.22.0"
    url="https://github.com/fastly/Viceroy/releases/download/v${version}/viceroy_v${version}_linux-amd64.tar.gz"
    sha256="03f66f27275e8adc0c1857c4f571bd6f5ae997e38cc43760b19c6840a92b298d"
    member="viceroy"
    ;;
  spin)
    version="4.3.0"
    url="https://github.com/spinframework/spin/releases/download/v${version}/spin-v${version}-linux-amd64.tar.gz"
    sha256="3fa861347fa3da44f4350d937a8e3d3749b5a3309717104f858ea5c627db5ac7"
    member="spin"
    ;;
  gitleaks)
    version="8.30.1"
    url="https://github.com/gitleaks/gitleaks/releases/download/v${version}/gitleaks_${version}_linux_x64.tar.gz"
    sha256="551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb"
    member="gitleaks"
    ;;
  cosign)
    version="3.1.5"
    url="https://github.com/sigstore/cosign/releases/download/v${version}/cosign-linux-amd64"
    sha256="912502def4baf810eaf36b210a4f51e1da214f9f6d664e2a9a2154cfc67ee0d6"
    member=""
    ;;
  syft)
    version="1.57.2"
    url="https://github.com/anchore/syft/releases/download/v${version}/syft_${version}_linux_amd64.tar.gz"
    sha256="ad92bd3ec1b94a3df01d4d0aec199afa9c42b72e86da436ff5f837914d32706b"
    member="syft"
    ;;
  wkg)
    version="0.16.2"
    url="https://github.com/bytecodealliance/wasm-pkg-tools/releases/download/v${version}/wkg-x86_64-unknown-linux-gnu"
    sha256="3cf5061a8743c87fb29ea999cb536fc3860d0413b41745ab8bd421d88ba736bd"
    member=""
    ;;
  kind)
    version="0.33.0"
    url="https://github.com/kubernetes-sigs/kind/releases/download/v${version}/kind-linux-amd64"
    sha256="aee6151561422756b764a4ae28e7f44cda5af5a9eead3cc9985112b1de8d8e0d"
    member=""
    ;;
  kubectl)
    version="1.37.2"
    url="https://dl.k8s.io/release/v${version}/bin/linux/amd64/kubectl"
    sha256="c04487523e7aa7d1493f7808174c899db93d7a9cf57531420cd76b9bd415f8f4"
    member=""
    ;;
  helm)
    version="4.3.2"
    url="https://get.helm.sh/helm-v${version}-linux-amd64.tar.gz"
    sha256="d1c0278d46beab79582d7e50f5b3dc206944ba8e577cde618513fd07daa53983"
    member="linux-amd64/helm"
    ;;
  kubeconform)
    version="0.8.0"
    url="https://github.com/yannh/kubeconform/releases/download/v${version}/kubeconform-linux-amd64.tar.gz"
    sha256="9bc2bffbf71f261128533edaf912153948b7ff238f9a531ae6d34466ec287883"
    member="kubeconform"
    ;;
  *)
    echo "no pin for ${tool}" >&2
    exit 2
    ;;
esac

if [[ -z "$member" ]]; then
  archive="${RUNNER_TEMP:-/tmp}/${tool}"
else
  archive="${RUNNER_TEMP:-/tmp}/${tool}.${url##*.}"
fi
curl -sSfL --proto '=https' --tlsv1.2 --retry 3 --retry-delay 2 --retry-all-errors -o "$archive" "$url"
downloaded="$(sha256sum < "$archive" | cut -d ' ' -f 1)"
if [[ "$downloaded" != "$sha256" ]]; then
  echo "${tool} ${version}: the download's SHA-256 is ${downloaded}, not the pinned ${sha256}" >&2
  exit 1
fi
mkdir -p "${HOME}/.cargo/bin"
case "$archive" in
  "${RUNNER_TEMP:-/tmp}/${tool}") install -m 0755 "$archive" "${HOME}/.cargo/bin/${tool}" ;;
  *.zip) unzip -o -j "$archive" "$member" -d "${HOME}/.cargo/bin" ;;
  *.xz) tar xJf "$archive" -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" ;;
  *) tar xzf "$archive" -C "${HOME}/.cargo/bin" --strip-components="$(tr -cd '/' <<<"$member" | wc -c)" "$member" ;;
esac
rm -f "$archive"
echo "${tool} ${version}"
