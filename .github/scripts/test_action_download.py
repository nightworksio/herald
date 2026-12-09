"""The Action's download of a release's binary, .github/action/download.sh: python3 -m unittest discover .github/scripts"""
import hashlib
import io
import os
import pathlib
import subprocess
import sys
import tarfile
import tempfile
import unittest

DOWNLOAD = pathlib.Path(__file__).resolve().parent.parent / "action" / "download.sh"
REPOSITORY = "nightworksio/herald"
ARCHIVE = "herald-x86_64-unknown-linux-musl.tar.gz"
ATTESTED = "a" * 40
GH = """#!{python}
import pathlib, shutil, sys
arguments = sys.argv[1:]
with open({asked!r}, "a") as asked:
    asked.write(" ".join(arguments) + "\\n")
if arguments[:2] == ["release", "download"]:
    directory = pathlib.Path(arguments[arguments.index("--dir") + 1])
    for at, argument in enumerate(arguments):
        if argument == "--pattern":
            name = arguments[at + 1]
            if (directory / name).exists():
                sys.stderr.write(f"{{directory / name}} already exists (use `--clobber` to overwrite file or `--skip-existing` to skip file)\\n")
                sys.exit(1)
            shutil.copy(pathlib.Path({assets!r}) / name, directory / name)
    sys.exit(0)
if arguments[:2] == ["attestation", "verify"]:
    if "--source-digest" in arguments and arguments[arguments.index("--source-digest") + 1] != {attested!r}:
        sys.stderr.write("the source repository digest does not match\\n")
        sys.exit(1)
    sys.exit(0)
sys.exit(2)
"""


class Download(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.assets = self.folder / "assets"
        self.assets.mkdir()
        self.temp = self.folder / "temp"
        self.temp.mkdir()
        self.output = self.folder / "output"
        self.asked = self.folder / "asked"
        packed = io.BytesIO()
        with tarfile.open(fileobj=packed, mode="w:gz") as archive:
            binary = tarfile.TarInfo("herald")
            body = b"#!/bin/sh\n"
            binary.size = len(body)
            archive.addfile(binary, io.BytesIO(body))
        (self.assets / ARCHIVE).write_bytes(packed.getvalue())
        self.listed(hashlib.sha256(packed.getvalue()).hexdigest())
        gh = self.folder / "gh"
        gh.write_text(GH.format(
            python=sys.executable, asked=str(self.asked), assets=str(self.assets), attested=ATTESTED,
        ))
        gh.chmod(0o755)

    def listed(self, digest: str):
        (self.assets / "SHA256SUMS").write_text(f"{digest}  {ARCHIVE}\n")

    def downloaded(self, commit: str = "") -> subprocess.CompletedProcess:
        self.output.write_text("")
        self.asked.write_text("")
        env = {
            "PATH": f"{self.folder}{os.pathsep}{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(self.output),
            "RUNNER_TEMP": str(self.temp),
            "RUNNER_OS": "Linux",
            "RUNNER_ARCH": "X64",
            "RELEASE": "v0.1.0",
            "COMMIT": commit,
            "ACTION_REPOSITORY": REPOSITORY,
        }
        return subprocess.run(["bash", str(DOWNLOAD)], env=env, capture_output=True, text=True, check=False)

    def verified(self) -> str:
        return next(line for line in self.asked.read_text().splitlines() if line.startswith("attestation verify"))

    def written(self) -> pathlib.Path:
        said = self.output.read_text()
        self.assertTrue(said.startswith("binary=") and said.endswith("\n"), said)
        return pathlib.Path(said.removeprefix("binary=").removesuffix("\n"))

    def extracted(self) -> list[pathlib.Path]:
        return sorted(self.temp.glob("herald.*/herald"))

    def test_a_release_is_verified_for_its_tag_and_extracted(self):
        done = self.downloaded()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        binary = self.written()
        self.assertEqual(self.extracted(), [binary])
        self.assertEqual(
            self.verified(),
            f"attestation verify {binary.parent}/{ARCHIVE} --repo {REPOSITORY} --signer-workflow {REPOSITORY}/.github/workflows/release-build.yml"
            " --source-ref refs/tags/v0.1.0 --deny-self-hosted-runners",
        )

    def test_a_release_chosen_by_its_commit_is_verified_for_that_commit(self):
        done = self.downloaded(ATTESTED)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn(f"--source-ref refs/tags/v0.1.0 --source-digest {ATTESTED} ", self.verified())
        self.assertEqual(self.extracted(), [self.written()])

    def test_each_use_in_a_job_downloads_and_keeps_its_own_binary(self):
        first = self.downloaded()
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        kept = self.written()
        second = self.downloaded()
        self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
        binary = self.written()
        self.assertNotEqual(binary.parent, kept.parent)
        self.assertEqual(self.extracted(), sorted([kept, binary]))
        self.assertTrue(self.verified().startswith(f"attestation verify {binary.parent}/{ARCHIVE} "), self.verified())

    def test_an_attestation_for_another_commit_stops_before_extracting(self):
        done = self.downloaded("b" * 40)
        self.assertNotEqual(done.returncode, 0)
        self.assertEqual(self.output.read_text(), "")
        self.assertEqual(self.extracted(), [])

    def test_a_checksum_that_does_not_match_stops_before_verifying(self):
        self.listed("0" * 64)
        done = self.downloaded()
        self.assertEqual(done.returncode, 1)
        self.assertIn(f"::error::{ARCHIVE}'s SHA-256 is ", done.stdout)
        self.assertNotIn("attestation verify", self.asked.read_text())
        self.assertEqual(self.extracted(), [])

    def test_a_runner_with_no_binary_is_refused(self):
        done = subprocess.run(
            ["bash", str(DOWNLOAD)],
            env={"PATH": os.environ["PATH"], "RUNNER_OS": "Linux", "RUNNER_ARCH": "ARM", "GITHUB_OUTPUT": str(self.output)},
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::herald has no binary for Linux on ARM", done.stdout)


if __name__ == "__main__":
    unittest.main()
