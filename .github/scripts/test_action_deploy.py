"""The Action's deploy of a release's archive, .github/action/deploy.sh: python3 -m unittest discover .github/scripts"""
import hashlib
import io
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

ACTION = pathlib.Path(__file__).resolve().parent.parent / "action"
REPOSITORY = "nightworksio/herald"
WATCHED = (
    "CLOUDFLARE_API_TOKEN", "CLOUDFLARE_ACCOUNT_ID", "WRANGLER_SEND_METRICS", "DENO_TOKEN", "DENO_APP", "GH_TOKEN",
    "CLOUDFLARE_TOKEN_INPUT", "CLOUDFLARE_ACCOUNT_INPUT", "DENO_TOKEN_INPUT", "DENO_APP_INPUT",
)
RECORDED = """#!{python}
import json, os, pathlib, shutil, sys
arguments = sys.argv[1:]
with open({log!r}, "a") as log:
    log.write(json.dumps({{
        "program": {name!r},
        "arguments": arguments,
        "cwd": os.getcwd(),
        "env": {{name: value for name, value in os.environ.items() if name in {watched!r}}},
    }}) + "\\n")
"""
GH = """
if arguments[:2] == ["release", "download"]:
    directory = pathlib.Path(arguments[arguments.index("--dir") + 1])
    for at, argument in enumerate(arguments):
        if argument == "--pattern":
            shutil.copy(pathlib.Path({assets!r}) / arguments[at + 1], directory / arguments[at + 1])
    sys.exit(0)
if arguments[:2] == ["attestation", "verify"]:
    sys.exit(0 if pathlib.Path({attested!r}).exists() else 1)
sys.exit(2)
"""
NPM = """
if arguments[0] == "ci":
    bin = pathlib.Path(arguments[arguments.index("--prefix") + 1]) / "node_modules" / ".bin"
    bin.mkdir(parents=True, exist_ok=True)
    (bin / "wrangler").write_text({wrangler!r})
    (bin / "wrangler").chmod(0o755)
"""
HERALD = """
sys.exit(int(pathlib.Path({doctored!r}).read_text()))
"""
ARCHIVES = {
    "herald-wasm-worker": {"worker/wrangler.toml": "name = \"herald\"\n", "worker/files.mjs": "export default {};\n", "worker/worker.mjs": "", "pkg/herald_wasm_bg.wasm": "\0asm"},
    "herald-wasm-worker-models": {"worker/wrangler.toml": "name = \"herald\"\n", "worker/files.mjs": "", "worker/worker.mjs": "", "pkg/herald_wasm_bg.wasm": "\0asm models"},
    "herald-wasm-deno": {"deno/main.ts": "", "pkg/herald_wasm_bg.wasm": "\0asm"},
}


class Deploy(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.action = self.folder / "action"
        shutil.copytree(ACTION, self.action / ".github" / "action")
        (self.action / "deploy" / "tools").mkdir(parents=True)
        self.bin = self.folder / "bin"
        self.bin.mkdir()
        self.assets = self.folder / "assets"
        self.assets.mkdir()
        self.temp = self.folder / "temp"
        self.temp.mkdir()
        self.repository = self.folder / "repository"
        (self.repository / "tree" / "worker").mkdir(parents=True)
        (self.repository / "herald.toml").write_text("version = 1\n")
        (self.repository / "tree" / "worker" / "wrangler.toml").write_text("name = \"mine\"\n")
        (self.repository / "tree" / "templates.md").write_text("{{ tag }}\n")
        self.log = self.folder / "log"
        self.attested = self.folder / "attested"
        self.attested.touch()
        self.doctored = self.folder / "doctored"
        self.doctored.write_text("0")
        sums = []
        for stem, files in ARCHIVES.items():
            packed = io.BytesIO()
            with tarfile.open(fileobj=packed, mode="w:gz") as archive:
                for path, text in files.items():
                    member = tarfile.TarInfo(f"{stem}/{path}")
                    member.size = len(text.encode())
                    archive.addfile(member, io.BytesIO(text.encode()))
            (self.assets / f"{stem}.tar.gz").write_bytes(packed.getvalue())
            sums.append(f"{hashlib.sha256(packed.getvalue()).hexdigest()}  {stem}.tar.gz\n")
        (self.assets / "SHA256SUMS").write_text("".join(sums))
        self.fake(self.bin / "gh", "gh", GH.format(assets=str(self.assets), attested=str(self.attested)))
        self.fake(self.bin / "npm", "npm", NPM.format(wrangler=self.recorder("wrangler", "")))
        self.herald = self.fake(self.folder / "herald", "herald", HERALD.format(doctored=str(self.doctored)))
        self.fake(self.action / ".github" / "action" / "deno.py", "deno.py", "")

    def recorder(self, name: str, tail: str) -> str:
        return RECORDED.format(python=sys.executable, log=str(self.log), name=name, watched=WATCHED) + tail

    def fake(self, path: pathlib.Path, name: str, tail: str) -> pathlib.Path:
        path.write_text(self.recorder(name, tail))
        path.chmod(0o755)
        return path

    def deployed(self, **inputs: str) -> subprocess.CompletedProcess:
        self.log.write_text("")
        env = {
            "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
            "RUNNER_TEMP": str(self.temp),
            "HERALD": str(self.herald),
            "CONFIG": "herald.toml",
            "RELEASE": "v0.2.0",
            "ACTION_REPOSITORY": REPOSITORY,
            "GH_TOKEN": "gh-token",
            "PYTHONDONTWRITEBYTECODE": "1",
        }
        env.update({name.upper(): value for name, value in inputs.items()})
        script = self.action / ".github" / "action" / "deploy.sh"
        return subprocess.run(["bash", str(script)], env=env, cwd=self.repository, capture_output=True, text=True, check=False)

    def ran(self) -> list:
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def programs(self) -> list:
        return [ran["program"] for ran in self.ran()]

    def worker(self, **inputs: str) -> subprocess.CompletedProcess:
        return self.deployed(host="worker", cloudflare_token_input="cf-token", cloudflare_account_input="cf-account", **inputs)

    def deno(self, **inputs: str) -> subprocess.CompletedProcess:
        return self.deployed(host="deno", deno_token_input="deno-token", deno_app_input="herald-app", **inputs)

    def test_a_worker_is_deployed_by_wrangler_with_the_cloudflare_credentials_alone(self):
        done = self.worker(tree="tree")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        ran = self.ran()
        self.assertEqual([one["program"] for one in ran], ["herald", "gh", "gh", "npm", "wrangler"])
        herald, download, verify, npm, wrangler = ran
        self.assertEqual(
            herald["arguments"],
            ["--config=herald.toml", "doctor", "--layer=worker", "--wrangler=tree/worker/wrangler.toml"],
        )
        self.assertEqual(wrangler["arguments"], ["deploy"])
        root = self.temp / "herald-deploy" / "herald-wasm-worker"
        self.assertEqual(pathlib.Path(wrangler["cwd"]).resolve(), (root / "worker").resolve())
        self.assertEqual(
            wrangler["env"],
            {"CLOUDFLARE_API_TOKEN": "cf-token", "CLOUDFLARE_ACCOUNT_ID": "cf-account", "WRANGLER_SEND_METRICS": "false"},
        )
        for other in (herald, npm):
            self.assertEqual(other["env"], {})
        for gh in (download, verify):
            self.assertEqual(gh["env"], {"GH_TOKEN": "gh-token"})
        self.assertEqual((root / "worker" / "herald.toml").read_text(), "version = 1\n")
        self.assertEqual((root / "worker" / "wrangler.toml").read_text(), "name = \"mine\"\n")
        self.assertEqual((root / "templates.md").read_text(), "{{ tag }}\n")
        self.assertEqual((root / "pkg" / "herald_wasm_bg.wasm").read_text(), "\0asm")

    def test_a_worker_with_models_deploys_the_archive_built_with_them(self):
        done = self.worker(models="true")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.ran()[0]["arguments"], ["--config=herald.toml", "doctor", "--layer=worker"])
        verify = self.ran()[2]
        self.assertIn("herald-wasm-worker-models.tar.gz", verify["arguments"][2])
        root = self.temp / "herald-deploy" / "herald-wasm-worker-models"
        self.assertEqual((root / "pkg" / "herald_wasm_bg.wasm").read_text(), "\0asm models")
        self.assertEqual((root / "worker" / "herald.toml").read_text(), "version = 1\n")

    def test_the_deno_token_is_sent_to_deno_deploy_alone(self):
        done = self.deno()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        ran = self.ran()
        self.assertEqual([one["program"] for one in ran], ["herald", "gh", "gh", "deno.py"])
        root = self.temp / "herald-deploy" / "herald-wasm-deno"
        self.assertEqual(ran[0]["arguments"], ["--config=herald.toml", "doctor", "--layer=deno"])
        self.assertEqual(ran[0]["env"], {})
        self.assertEqual(ran[3]["env"], {"DENO_TOKEN": "deno-token", "DENO_APP": "herald-app"})
        self.assertEqual(pathlib.Path(ran[3]["arguments"][0]).resolve(), root.resolve())
        self.assertEqual((root / "herald.toml").read_text(), "version = 1\n")

    def test_an_archive_whose_attestation_fails_is_not_deployed(self):
        self.attested.unlink()
        done = self.worker()
        self.assertNotEqual(done.returncode, 0)
        self.assertEqual(self.programs(), ["herald", "gh", "gh"])
        self.assertFalse((self.temp / "herald-deploy" / "herald-wasm-worker").exists())

    def test_an_archive_that_does_not_match_its_checksum_is_not_verified_or_deployed(self):
        sums = self.assets / "SHA256SUMS"
        sums.write_text(sums.read_text().replace("herald-wasm-deno.tar.gz", "other.tar.gz"))
        done = self.deno()
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::herald-wasm-deno.tar.gz's SHA-256 is ", done.stdout)
        self.assertEqual(self.programs(), ["herald", "gh"])

    def test_a_config_doctor_finds_a_gap_in_is_neither_downloaded_nor_deployed(self):
        self.doctored.write_text("2")
        done = self.worker()
        self.assertEqual(done.returncode, 2)
        self.assertEqual(self.programs(), ["herald"])

    def test_a_tree_replaces_none_of_the_archive_s_files_but_the_operator_s_own(self):
        (self.repository / "tree" / "pkg").mkdir()
        (self.repository / "tree" / "pkg" / "herald_wasm_bg.wasm").write_text("mine")
        done = self.worker(tree="tree")
        self.assertEqual(done.returncode, 1)
        self.assertIn(
            "::error::herald's tree input holds pkg/herald_wasm_bg.wasm, which the release's archive holds: it replaces worker/wrangler.toml and worker/files.mjs alone",
            done.stdout,
        )
        self.assertNotIn("wrangler", self.programs())
        (self.repository / "tree" / "pkg" / "herald_wasm_bg.wasm").unlink()
        (self.repository / "tree" / "pkg" / "herald_wasm_bg.wasm").symlink_to(self.repository / "herald.toml")
        done = self.worker(tree="tree")
        self.assertEqual(done.returncode, 1)
        self.assertNotIn("wrangler", self.programs())

    def test_a_missing_config_or_tree_is_refused_before_doctor(self):
        done = self.worker(config="missing.toml")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::herald's config input names missing.toml, which is not a file", done.stdout)
        done = self.deno(tree="missing")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::herald's tree input names missing, which is not a directory", done.stdout)
        self.assertEqual(self.programs(), [])


if __name__ == "__main__":
    unittest.main()
