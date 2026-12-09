"""The release tag's check, .github/scripts/signed-tag.sh: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import subprocess
import tempfile
import unittest

SIGNED_TAG = pathlib.Path(__file__).resolve().parent / "signed-tag.sh"
SIGNER = "maintainer@example.com"


class SignedTag(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.repository = self.folder / "repository"
        self.repository.mkdir()
        self.temp = self.folder / "temp"
        self.temp.mkdir()
        self.env = {
            "PATH": os.environ["PATH"],
            "HOME": str(self.folder),
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "maintainer",
            "GIT_AUTHOR_EMAIL": SIGNER,
            "GIT_COMMITTER_NAME": "maintainer",
            "GIT_COMMITTER_EMAIL": SIGNER,
        }
        self.key = self.made_key("key")
        self.git("init", "--quiet", "--initial-branch=main")
        self.git("config", "gpg.format", "ssh")
        self.git("config", "commit.gpgsign", "false")
        (self.repository / ".github").mkdir()
        public = self.key.with_suffix(".pub").read_text().split()
        (self.repository / ".github" / "allowed_signers").write_text(f'{SIGNER} namespaces="git" {public[0]} {public[1]}\n')
        self.git("add", ".github/allowed_signers")
        self.git("commit", "--quiet", "--message", "signers")
        self.on_main = self.git("rev-parse", "HEAD")
        self.git("update-ref", "refs/remotes/origin/main", self.on_main)

    def made_key(self, name: str) -> pathlib.Path:
        key = self.folder / name
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", SIGNER, "-f", str(key)], check=True, env=self.env)
        return key

    def git(self, *arguments: str) -> str:
        return subprocess.run(
            ["git", *arguments], cwd=self.repository, env=self.env, check=True, capture_output=True, text=True,
        ).stdout.strip()

    def signed(self, tag: str, key: pathlib.Path, commit: str = "HEAD"):
        self.git("-c", f"user.signingkey={key}", "tag", "--sign", "--message", tag, tag, commit)

    def checked(self, tag: str, commit: str = "") -> subprocess.CompletedProcess:
        env = {**self.env, "TAG": tag, "DEFAULT_BRANCH": "main", "RUNNER_TEMP": str(self.temp)}
        if commit:
            env["COMMIT"] = commit
        return subprocess.run(["bash", str(SIGNED_TAG)], cwd=self.repository, env=env, capture_output=True, text=True, check=False)

    def test_a_tag_signed_by_a_listed_key_on_main_passes(self):
        self.signed("v0.2.0", self.key)
        done = self.checked("v0.2.0")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn(f"v0.2.0 is signed by a key main's .github/allowed_signers names, at {self.on_main} on main.", done.stdout)

    def test_a_tag_at_the_commit_its_push_named_passes(self):
        self.signed("v0.2.0", self.key)
        done = self.checked("v0.2.0", self.on_main)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)

    def test_a_tag_at_another_commit_than_its_push_named_is_refused(self):
        self.signed("v0.2.0", self.key)
        done = self.checked("v0.2.0", "c" * 40)
        self.assertEqual(done.returncode, 1)
        self.assertIn(f"::error::v0.2.0 is at {self.on_main}, not at {'c' * 40}, the commit its push named.", done.stdout)

    def test_a_lightweight_tag_is_refused(self):
        self.git("tag", "v0.2.0")
        done = self.checked("v0.2.0")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::v0.2.0 is a lightweight tag; a release tag is signed: git tag -s v0.2.0.", done.stdout)

    def test_a_tag_signed_by_a_key_main_does_not_list_is_refused(self):
        self.signed("v0.2.0", self.made_key("other"))
        done = self.checked("v0.2.0")
        self.assertNotEqual(done.returncode, 0)
        self.assertNotIn("::error::", done.stdout)
        self.assertIn("signature", done.stderr.lower())

    def test_signers_are_read_from_main_and_not_from_the_tag(self):
        other = self.made_key("other")
        signers = self.repository / ".github" / "allowed_signers"
        listed = signers.read_text()
        public = other.with_suffix(".pub").read_text().split()
        signers.write_text(f'{SIGNER} namespaces="git" {public[0]} {public[1]}\n')
        self.git("commit", "--quiet", "--all", "--message", "other signers")
        self.signed("v0.2.0", other)
        signers.write_text(listed)
        self.git("commit", "--quiet", "--all", "--message", "signers again")
        self.git("update-ref", "refs/remotes/origin/main", self.git("rev-parse", "HEAD"))
        done = self.checked("v0.2.0")
        self.assertNotEqual(done.returncode, 0)
        self.assertNotIn("::error::", done.stdout)
        self.assertIn("signature", done.stderr.lower())

    def test_a_tag_on_a_commit_off_main_is_refused(self):
        self.git("checkout", "--quiet", "-b", "side")
        self.git("commit", "--quiet", "--allow-empty", "--message", "off main")
        self.signed("v0.2.0", self.key)
        done = self.checked("v0.2.0")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::v0.2.0 points at a commit that is not on main.", done.stdout)

    def test_main_without_allowed_signers_verifies_nothing(self):
        self.git("rm", "--quiet", ".github/allowed_signers")
        self.git("commit", "--quiet", "--message", "no signers")
        self.git("update-ref", "refs/remotes/origin/main", self.git("rev-parse", "HEAD"))
        self.signed("v0.2.0", self.key)
        done = self.checked("v0.2.0")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::main has no .github/allowed_signers, so no tag can be verified and nothing is released.", done.stdout)


if __name__ == "__main__":
    unittest.main()
