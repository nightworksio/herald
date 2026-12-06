"""Deploys an unpacked Deno archive as a new revision of the Deno Deploy app
DENO_APP, with the organization access token DENO_TOKEN as each request's
bearer and sent to Deno Deploy's API alone, and waits until the revision
has started (ADR-0136): python3 -I deno.py <directory>"""
import base64
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.deno.com/v2"
BUILT = 600
EVERY = 5
STARTED = "succeeded"
STOPPED = ("failed", "skipped")
REVISION = re.compile(r"[A-Za-z0-9_-]{1,128}")


def assets(root: pathlib.Path) -> dict:
    """Each file under root as an asset under its path."""
    return {
        path.relative_to(root).as_posix(): {
            "kind": "file",
            "encoding": "base64",
            "content": base64.b64encode(path.read_bytes()).decode("ascii"),
        }
        for path in sorted(root.rglob("*"))
        if path.is_file()
    }


def asked(token: str, method: str, path: str, body: dict | None = None, opened=urllib.request.urlopen) -> dict:
    """Deno Deploy's answer to method at path, as JSON."""
    request = urllib.request.Request(
        API + path,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
        method=method,
    )
    try:
        with opened(request, timeout=60) as answer:
            return json.load(answer)
    except urllib.error.HTTPError as refused:
        raise SystemExit(f"Deno Deploy answered {method} {path} with {refused.code}: {refused.read().decode(errors='replace')}") from None


def deployed(root: pathlib.Path, app: str, token: str, opened=urllib.request.urlopen, sleep=time.sleep, clock=time.monotonic) -> str:
    """The address the new revision of app serves at, once it has started."""
    revision = asked(token, "POST", f"/apps/{urllib.parse.quote(app, safe='')}/deploy", {"assets": assets(root)}, opened)
    identity = revision.get("id")
    if not isinstance(identity, str) or not REVISION.fullmatch(identity):
        raise SystemExit("Deno Deploy named no revision")
    revision_path = f"/revisions/{urllib.parse.quote(identity, safe='')}"
    until = clock() + BUILT
    while True:
        revision = asked(token, "GET", revision_path, opened=opened)
        status = revision.get("status")
        if status == STARTED:
            break
        if status in STOPPED:
            raise SystemExit(
                f"the revision {identity} did not start: {revision.get('failure_reason')} {revision.get('failure_detail')}"
            )
        if clock() >= until:
            raise SystemExit(f"the revision {identity} had not started after {BUILT} seconds")
        sleep(EVERY)
    hosts = [host for timeline in revision.get("timelines") or [] for host in timeline.get("hostnames") or []]
    return f"https://{hosts[0]}" if hosts else ""


def main() -> None:
    root = pathlib.Path(sys.argv[1])
    address = deployed(root, os.environ["DENO_APP"], os.environ["DENO_TOKEN"])
    print(f"Deno Deploy serves the revision at {address}." if address else "Deno Deploy started the revision.")


if __name__ == "__main__":
    main()
