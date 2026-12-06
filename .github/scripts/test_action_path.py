"""The Action's herald on the job's PATH, .github/action/path.sh: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import subprocess
import tempfile
import unittest

PATH = pathlib.Path(__file__).resolve().parent.parent / "action" / "path.sh"


class Path(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.output = self.folder / "output"
        self.output.write_text("")
        self.path = self.folder / "path"
        self.path.write_text("")
        (self.folder / "bin").mkdir()
        self.herald = self.folder / "bin" / "herald"
        self.herald.write_text("#!/bin/sh\n[ \"$1\" = --version ] && echo 'herald 0.2.0'\n")
        self.herald.chmod(0o755)

    def ran(self) -> subprocess.CompletedProcess:
        return subprocess.run(
            ["bash", str(PATH)],
            env={"PATH": os.environ["PATH"], "HERALD": str(self.herald), "GITHUB_OUTPUT": str(self.output), "GITHUB_PATH": str(self.path)},
            capture_output=True, text=True, check=False,
        )

    def test_the_binary_s_directory_is_put_on_the_path_and_its_path_and_version_are_outputs(self):
        done = self.ran()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.path.read_text(), f"{self.folder / 'bin'}\n")
        self.assertEqual(self.output.read_text(), f"binary={self.herald}\nversion=0.2.0\n")

    def test_a_binary_that_does_not_run_stops_the_step(self):
        self.herald.write_text("#!/bin/sh\nexit 3\n")
        done = self.ran()
        self.assertEqual(done.returncode, 3)
        self.assertEqual(self.path.read_text(), "")
        self.assertEqual(self.output.read_text(), "")


if __name__ == "__main__":
    unittest.main()
