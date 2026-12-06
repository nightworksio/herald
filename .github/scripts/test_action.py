"""The Action's run of herald, .github/action/run.sh: python3 -m unittest discover .github/scripts"""
import os
import pathlib
import subprocess
import tempfile
import unittest

RUN = pathlib.Path(__file__).resolve().parent.parent / "action" / "run.sh"
PULL_REQUEST_EVENTS = ("pull_request", "pull_request_target")
REFUSED_WRITE = "herald takes no write step (--apply) in a job a {} event starts"


class Run(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.folder = pathlib.Path(self.directory.name)
        self.ran = self.folder / "ran"
        self.output = self.folder / "output"
        self.herald = self.folder / "herald"
        self.herald.write_text(f"#!/bin/sh\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{self.ran}'\n")
        self.herald.chmod(0o755)

    def run_sh(self, mode: str, event: str = "release", **inputs: str) -> subprocess.CompletedProcess:
        self.output.write_text("")
        env = {
            "PATH": os.environ["PATH"],
            "HERALD": str(self.herald),
            "CONFIG": "herald.toml",
            "GITHUB_EVENT_NAME": event,
            "GITHUB_OUTPUT": str(self.output),
        }
        env.update({name.upper(): value for name, value in inputs.items()})
        return subprocess.run(["bash", str(RUN), mode], env=env, capture_output=True, text=True, cwd=self.folder, check=False)

    def arguments(self, event: str = "release", **inputs: str) -> list:
        self.ran.unlink(missing_ok=True)
        checked = self.run_sh("check", event, **inputs)
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertEqual(self.output.read_text(), "")
        self.assertFalse(self.ran.exists())
        ran = self.run_sh("run", event, **inputs)
        self.assertEqual(ran.returncode, 0, ran.stdout + ran.stderr)
        return self.ran.read_text().split("\0")[:-1]

    def refused(self, said: str, event: str = "release", **inputs: str):
        self.ran.unlink(missing_ok=True)
        for mode in ("check", "run"):
            answered = self.run_sh(mode, event, **inputs)
            self.assertEqual(answered.returncode, 1, mode)
            self.assertIn(f"::error::{said}", answered.stdout, mode)
            self.assertTrue(self.output.read_text().startswith(f"refused={said}"), mode)
            self.assertEqual(len(self.output.read_text().splitlines()), 1, mode)
            self.assertFalse(self.ran.exists(), mode)


class Command(Run):
    def test_neither_command_nor_args_announces_the_runs_release(self):
        self.assertEqual(self.arguments(), ["--config=herald.toml", "announce", "--from", "github"])

    def test_announce_takes_the_tag_as_one_argument(self):
        self.assertEqual(
            self.arguments(command="announce", tag="v1.2.3", private="true"),
            ["--config=herald.toml", "announce", "--from", "github", "--release=v1.2.3", "--private"],
        )

    def test_poll_and_housekeep_run_as_named(self):
        self.assertEqual(self.arguments(command="poll", private="true"), ["--config=herald.toml", "poll", "--private"])
        self.assertEqual(self.arguments(command="housekeep"), ["--config=herald.toml", "housekeep"])

    def test_doctor_checks_online_where_online_says(self):
        self.assertEqual(self.arguments(command="doctor"), ["--config=herald.toml", "doctor"])
        self.assertEqual(self.arguments(command="doctor", online="true"), ["--config=herald.toml", "doctor", "--online"])

    def test_merge_queue_is_a_dry_run_unless_apply_says(self):
        self.assertEqual(self.arguments(command="merge-queue"), ["--config=herald.toml", "merge-queue"])
        for event in PULL_REQUEST_EVENTS:
            self.assertEqual(self.arguments(event, command="merge-queue", apply="false"), ["--config=herald.toml", "merge-queue"])

    def test_merge_queue_takes_its_queue_after_every_option(self):
        self.assertEqual(
            self.arguments("schedule", command="merge-queue", queue="--apply", apply="true", private="true"),
            ["--config=herald.toml", "merge-queue", "--apply", "--private", "--", "--apply"],
        )
        for event in PULL_REQUEST_EVENTS:
            self.assertEqual(
                self.arguments(event, command="merge-queue", queue="--apply"),
                ["--config=herald.toml", "merge-queue", "--", "--apply"],
            )

    def test_apply_is_refused_in_a_job_a_pull_request_event_starts(self):
        for event in PULL_REQUEST_EVENTS:
            self.refused(REFUSED_WRITE.format(event), event, command="merge-queue", queue="app-main", apply="true")

    def test_apply_is_taken_on_every_other_event(self):
        for event in ("schedule", "push", "workflow_dispatch", ""):
            self.assertEqual(
                self.arguments(event, command="merge-queue", queue="app-main", apply="true"),
                ["--config=herald.toml", "merge-queue", "--apply", "--", "app-main"],
            )

    def test_the_log_flags_come_before_the_command(self):
        self.assertEqual(
            self.arguments(command="poll", log_level="debug", log_format="json"),
            ["--config=herald.toml", "--log-level=debug", "--log-format=json", "poll"],
        )

    def test_an_unknown_command_is_refused(self):
        self.refused("herald's command input is announce, poll, housekeep, merge-queue, doctor or deploy", command="rerun")

    def test_an_input_another_command_takes_is_refused(self):
        self.refused("herald's tag input is announce's alone", command="poll", tag="v1.2.3")
        self.refused("herald's queue and apply inputs are merge-queue's alone", command="announce", queue="app-main")
        self.refused("herald's queue and apply inputs are merge-queue's alone", command="poll", apply="true")
        self.refused("herald's private input is announce's, poll's and merge-queue's alone", command="housekeep", private="true")
        self.refused("herald's private input is announce's, poll's and merge-queue's alone", command="doctor", private="true")
        self.refused("herald's online input is doctor's alone", command="announce", online="true")

    def test_a_boolean_input_is_true_or_false(self):
        self.refused("herald's apply input is true or false", command="merge-queue", apply="yes")
        self.refused("herald's private input is true or false", command="poll", private="TRUE")
        self.refused("herald's online input is true or false", command="doctor", online="1")


class Args(Run):
    def test_each_line_is_one_argument_trimmed_and_blank_lines_skipped(self):
        self.assertEqual(
            self.arguments(args="  merge-queue \r\n\n\tapp main\n--private\n"),
            ["--config=herald.toml", "merge-queue", "app main", "--private"],
        )

    def test_no_line_is_read_by_a_shell(self):
        touched = self.folder / "touched"
        lines = ["status", f"$(touch {touched})", f"`touch {touched}`", "; touch x", "*", "$HOME", "'quoted'"]
        self.assertEqual(self.arguments(args="\n".join(lines)), ["--config=herald.toml", *lines])
        self.assertFalse(touched.exists())
        self.assertFalse((self.folder / "x").exists())

    def test_every_write_step_is_refused_in_a_job_a_pull_request_event_starts(self):
        for event in PULL_REQUEST_EVENTS:
            for args in ("merge-queue\napp-main\n--apply", "rerun\nflaky\n--apply\n--job\n420@abc", "merge-queue\n--apply=true"):
                self.refused(REFUSED_WRITE.format(event), event, args=args)

    def test_a_dry_run_runs_in_a_job_a_pull_request_event_starts(self):
        for event in PULL_REQUEST_EVENTS:
            self.assertEqual(
                self.arguments(event, args="merge-queue\napp-main\n--private"),
                ["--config=herald.toml", "merge-queue", "app-main", "--private"],
            )

    def test_a_write_step_runs_on_every_other_event(self):
        self.assertEqual(
            self.arguments("schedule", args="merge-queue\n--apply"),
            ["--config=herald.toml", "merge-queue", "--apply"],
        )

    def test_args_runs_in_place_of_every_other_input(self):
        self.refused("herald's args input runs in place of its command input: give one of them", args="poll", command="poll")
        said = "herald's args input takes no tag, queue, apply, private or online input: give each as an argument"
        self.refused(said, args="poll", tag="v1.2.3")
        self.refused(said, args="merge-queue", queue="app-main")
        self.refused(said, args="merge-queue", apply="true")
        self.refused(said, args="poll", private="true")
        self.refused(said, args="doctor", online="true")

    def test_args_of_blank_lines_alone_is_refused(self):
        self.refused("herald's args input names no argument", args=" \n\n")


WORKER = {"host": "worker", "given_cloudflare_token": "true", "given_cloudflare_account": "true"}
DENO = {"host": "deno", "given_deno_token": "true", "given_deno_app": "true"}


class Deploy(Run):
    def checked(self, event: str = "push", **inputs: str):
        checked = self.run_sh("check", event, command="deploy", **inputs)
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertEqual(self.output.read_text(), "")

    def test_a_worker_or_deno_is_deployed_with_its_own_credentials_alone(self):
        self.checked(**WORKER)
        self.checked(**WORKER, models="true", tree="deploy")
        self.checked("release", **DENO, tree="deploy")
        self.refused(
            "herald deploys a Worker with the cloudflare-api-token and cloudflare-account-id inputs: give both",
            "push", command="deploy", host="worker", given_cloudflare_token="true",
        )
        self.refused(
            "herald deploys to Deno Deploy with the deno-token and deno-app inputs: give both",
            "push", command="deploy", host="deno", given_deno_app="true",
        )
        self.refused("herald's deno-token and deno-app inputs deploy to Deno Deploy alone", "push", command="deploy", **WORKER, given_deno_token="true")
        said = "herald's cloudflare-api-token, cloudflare-account-id and models inputs deploy a Worker alone"
        self.refused(said, "push", command="deploy", **DENO, given_cloudflare_account="true")
        self.refused(said, "push", command="deploy", **DENO, models="true")

    def test_a_host_is_a_worker_or_deno(self):
        for host in ("", "lambda", "Worker"):
            self.refused("herald's host input is worker or deno", "push", command="deploy", host=host, given_deno_token="true", given_deno_app="true")

    def test_a_deploy_s_inputs_are_refused_on_every_other_command(self):
        said = "herald's host, models, tree, cloudflare-api-token, cloudflare-account-id, deno-token and deno-app inputs are deploy's alone"
        for inputs in (WORKER, {"models": "true"}, {"tree": "deploy"}, {"given_deno_app": "true"}, {"given_cloudflare_token": "true"}):
            self.refused(said, command="poll", **inputs)
            self.refused(said, args="poll", **inputs)
        self.refused("herald's private input is announce's, poll's and merge-queue's alone", command="deploy", private="true", **WORKER)
        self.refused("herald's models input is true or false", command="deploy", models="yes", **WORKER)

    def test_a_deploy_is_refused_in_a_job_a_pull_request_event_starts(self):
        for event in PULL_REQUEST_EVENTS:
            self.refused(
                f"herald deploys nothing in a job a {event} event starts, which may run a pull request's code: deploy on a push, a release or a schedule of the base repository's own (ADR-0087)",
                event, command="deploy", **WORKER,
            )

    def test_run_sh_leaves_a_deploy_to_deploy_sh(self):
        ran = self.run_sh("run", "push", command="deploy", **WORKER)
        self.assertEqual(ran.returncode, 1)
        self.assertIn("::error::run.sh runs no deploy: deploy.sh does", ran.stdout)
        self.assertFalse(self.ran.exists())


class Mode(Run):
    def test_the_script_takes_check_or_run(self):
        answered = self.run_sh("go")
        self.assertEqual(answered.returncode, 1)
        self.assertIn("::error::run.sh takes check or run", answered.stdout)


if __name__ == "__main__":
    unittest.main()
