#!/usr/bin/env bash
# The Action's deploy (ADR-0136). herald doctor checks CONFIG for HOST, a
# Cloudflare Worker or Deno Deploy, reading TREE's worker/wrangler.toml as
# the Worker's own where TREE holds one. RELEASE's archive for that host is
# downloaded, checked and verified as verified.sh does. TREE, a directory of
# the repository, is laid over it, replacing none of its files but the
# operator's own, a Worker's wrangler.toml and files.mjs, and CONFIG is put
# where the entry point reads it. It is then deployed with the host's
# credentials, each handed to the one program that sends it, wrangler for a
# Worker and deno.py for Deno Deploy, and to no other, as GH_TOKEN is to gh.
set -euo pipefail

refuse() {
  local message="$1"
  echo "::error::$message"
  exit 1
}

: "${HERALD:?HERALD is the binary that checks the config}"
: "${CONFIG:?CONFIG is the config deployed}"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tools="$(cd "$here/../.." && pwd)/deploy/tools"
MODELS="${MODELS:-false}"
TREE="${TREE:-}"
cloudflare_token="${CLOUDFLARE_TOKEN_INPUT:-}"
cloudflare_account="${CLOUDFLARE_ACCOUNT_INPUT:-}"
deno_token="${DENO_TOKEN_INPUT:-}"
deno_app="${DENO_APP_INPUT:-}"
gh_token="${GH_TOKEN:-}"
unset CLOUDFLARE_TOKEN_INPUT CLOUDFLARE_ACCOUNT_INPUT DENO_TOKEN_INPUT DENO_APP_INPUT GH_TOKEN

case "$HOST" in
  worker)
    stem=herald-wasm-worker
    if [[ "$MODELS" == true ]]; then
      stem=herald-wasm-worker-models
    fi
    config=worker/herald.toml
    ;;
  deno)
    stem=herald-wasm-deno
    config=herald.toml
    ;;
  *) refuse "herald's host input is worker or deno" ;;
esac
if [[ ! -f "$CONFIG" ]]; then
  refuse "herald's config input names $CONFIG, which is not a file"
fi
if [[ -n "$TREE" && ! -d "$TREE" ]]; then
  refuse "herald's tree input names $TREE, which is not a directory"
fi

doctoring=("--config=$CONFIG" doctor "--layer=$HOST")
if [[ "$HOST" == worker && -n "$TREE" && -f "$TREE/worker/wrangler.toml" ]]; then
  doctoring+=("--wrangler=$TREE/worker/wrangler.toml")
fi
"$HERALD" "${doctoring[@]}"

deploying="$RUNNER_TEMP/herald-deploy"
rm -rf "$deploying"
GH_TOKEN="$gh_token" bash "$here/verified.sh" "$stem.tar.gz" "$deploying/downloaded" "$deploying"
root="$deploying/$stem"
if [[ -n "$TREE" ]]; then
  while IFS= read -r -d '' file; do
    file="${file#./}"
    if [[ -e "$root/$file" && "$file" != worker/wrangler.toml && "$file" != worker/files.mjs ]]; then
      refuse "herald's tree input holds $file, which the release's archive holds: it replaces worker/wrangler.toml and worker/files.mjs alone"
    fi
  done < <(cd "$TREE" && find . ! -type d -print0)
  cp -R "$TREE/." "$root/"
fi
cp "$CONFIG" "$root/$config"
echo "herald $RELEASE's $stem.tar.gz, checked against the release's SHA256SUMS and its attested provenance, deploys with $CONFIG."

case "$HOST" in
  worker)
    npm ci --ignore-scripts --no-audit --no-fund --prefix "$tools"
    (
      cd "$root/worker"
      CLOUDFLARE_API_TOKEN="$cloudflare_token" CLOUDFLARE_ACCOUNT_ID="$cloudflare_account" \
        WRANGLER_SEND_METRICS=false "$tools/node_modules/.bin/wrangler" deploy
    )
    ;;
  deno)
    python=python3
    if ! command -v python3 > /dev/null; then
      python=python
    fi
    DENO_TOKEN="$deno_token" DENO_APP="$deno_app" "$python" -I "$here/deno.py" "$root"
    ;;
  *) refuse "herald's host input is worker or deno" ;;
esac
