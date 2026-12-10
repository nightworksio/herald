"""A CI tool's install, .github/scripts/install-tool.sh: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

INSTALL = pathlib.Path(__file__).resolve().parent / "install-tool.sh"
PINNED = re.search(r'Windows/ARM64\) platform="aarch64-pc-windows-msvc" ext="zip" sha256="([0-9a-f]{64})"',
                   INSTALL.read_text(encoding="utf-8")).group(1)
NEEDED = ("bash", "cut", "install", "mkdir", "rm", "tr", "wc")
FAKE = """#!{python}
import pathlib, sys, zipfile
arguments = sys.argv[1:]
with open({asked!r}, "a") as asked:
    asked.write({name!r} + " " + " ".join(arguments) + "\\n")
{body}
"""
BODIES = {
    "curl": "pathlib.Path(arguments[arguments.index('-o') + 1]).write_bytes(pathlib.Path({zipped!r}).read_bytes())",
    "sha256sum": "print({digest!r} + '  -')",
    "unzip": "into = pathlib.Path(arguments[arguments.index('-d') + 1])\n"
             "(into / arguments[3]).write_bytes(zipfile.ZipFile(arguments[2]).read(arguments[3]))",
    "7z": "into = pathlib.Path(next(a for a in arguments if a.startswith('-o'))[2:])\n"
          "(into / arguments[-1]).write_bytes(zipfile.ZipFile(arguments[-2]).read(arguments[-1]))",
    "cygpath": "print(arguments[-1])",
}


class Zip(unittest.TestCase):
    """cargo-auditable's Windows release, a zip, on a runner with unzip, or
    with 7-Zip alone."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = pathlib.Path(directory.name)
        self.bin = self.folder / "bin"
        self.bin.mkdir()
        for name in NEEDED:
            (self.bin / name).symlink_to(shutil.which(name))
        self.zipped = self.folder / "release.zip"
        with zipfile.ZipFile(self.zipped, "w") as archive:
            archive.writestr("cargo-auditable.exe", "MZ")
        self.asked = self.folder / "asked"

    def fake(self, name: str, digest: str = PINNED):
        body = BODIES[name].format(zipped=str(self.zipped), digest=digest)
        path = self.bin / name
        path.write_text(FAKE.format(python=sys.executable, asked=str(self.asked), name=name, body=body))
        path.chmod(0o755)

    def install(self) -> subprocess.CompletedProcess:
        environment = {"PATH": str(self.bin), "HOME": str(self.folder), "RUNNER_TEMP": str(self.folder),
                       "RUNNER_OS": "Windows", "RUNNER_ARCH": "ARM64"}
        return subprocess.run([str(self.bin / "bash"), str(INSTALL), "cargo-auditable"], env=environment,
                              capture_output=True, text=True, check=False)

    def installed(self) -> bytes:
        return (self.folder / ".cargo" / "bin" / "cargo-auditable.exe").read_bytes()

    def asked_of(self, name: str) -> list[str]:
        return [line.split(" ", 1)[1] for line in self.asked.read_text().splitlines() if line.split(" ", 1)[0] == name]

    def test_unzip_extracts_the_member_where_it_is_on_the_path(self):
        for name in ("curl", "sha256sum", "unzip", "7z"):
            self.fake(name)
        done = self.install()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.installed(), b"MZ")
        archive = str(self.folder / "cargo-auditable.zip")
        self.assertEqual(self.asked_of("unzip"), [f"-o -j {archive} cargo-auditable.exe -d {self.folder}/.cargo/bin"])
        self.assertEqual(self.asked_of("7z"), [])

    def sevenzipped(self, *names: str) -> None:
        for name in ("curl", "sha256sum", "7z", *names):
            self.fake(name)
        done = self.install()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.installed(), b"MZ")
        archive = str(self.folder / "cargo-auditable.zip")
        self.assertEqual(self.asked_of("7z"), [f"e -y -bso0 -bsp0 -o{self.folder}/.cargo/bin {archive} cargo-auditable.exe"])

    def test_7z_extracts_the_member_where_unzip_is_not_on_the_path(self):
        self.sevenzipped()

    def test_7z_is_given_the_directory_as_windows_names_it_where_cygpath_is_on_the_path(self):
        self.sevenzipped("cygpath")
        self.assertEqual(self.asked_of("cygpath"), [f"-w {self.folder}/.cargo/bin"])

    def test_a_zip_with_neither_unzip_nor_7z_on_the_path_is_refused(self):
        for name in ("curl", "sha256sum"):
            self.fake(name)
        done = self.install()
        self.assertEqual(done.returncode, 1)
        self.assertIn("cargo-auditable: neither unzip nor 7z is on the PATH to extract", done.stderr)

    def test_a_download_that_is_not_the_pinned_one_is_refused_before_it_is_extracted(self):
        self.fake("curl")
        self.fake("sha256sum", digest="0" * 64)
        self.fake("unzip")
        done = self.install()
        self.assertEqual(done.returncode, 1)
        self.assertIn(f"is {'0' * 64}, not the pinned {PINNED}", done.stderr)
        self.assertEqual(self.asked_of("unzip"), [])


if __name__ == "__main__":
    unittest.main()
