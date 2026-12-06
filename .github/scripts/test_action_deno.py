"""The Action's deploy to Deno Deploy, .github/action/deno.py: python3 -m unittest discover .github/scripts"""
import importlib.util
import io
import json
import pathlib
import tempfile
import unittest
import urllib.error

SPEC = importlib.util.spec_from_file_location("deno", pathlib.Path(__file__).resolve().parent.parent / "action" / "deno.py")
deno = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(deno)


class Answer(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


class DenoDeploy(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = pathlib.Path(self.directory.name)
        (self.root / "deno").mkdir()
        (self.root / "deno" / "main.ts").write_text("main")
        (self.root / "herald.toml").write_text("version = 1\n")
        self.asked = []
        self.answers = []
        self.now = 0.0

    def opened(self, request, timeout):
        self.asked.append((request.get_method(), request.full_url, dict(request.header_items()), request.data))
        status, body = self.answers.pop(0)
        if status >= 400:
            raise urllib.error.HTTPError(request.full_url, status, "refused", {}, io.BytesIO(json.dumps(body).encode()))
        return Answer(json.dumps(body).encode())

    def slept(self, seconds):
        self.now += seconds

    def deployed(self, app: str = "herald-app") -> str:
        return deno.deployed(self.root, app, "deno-token", self.opened, self.slept, lambda: self.now)

    def test_each_file_is_deployed_to_api_deno_com_alone_with_the_token_as_bearer(self):
        self.answers = [
            (200, {"id": "rev1"}),
            (200, {"status": "building"}),
            (200, {"status": "succeeded", "timelines": [{"hostnames": ["herald-app.deno.net"]}]}),
        ]
        self.assertEqual(self.deployed(), "https://herald-app.deno.net")
        method, url, headers, data = self.asked[0]
        self.assertEqual((method, url), ("POST", "https://api.deno.com/v2/apps/herald-app/deploy"))
        self.assertEqual(
            json.loads(data)["assets"],
            {
                "deno/main.ts": {"kind": "file", "encoding": "base64", "content": "bWFpbg=="},
                "herald.toml": {"kind": "file", "encoding": "base64", "content": "dmVyc2lvbiA9IDEK"},
            },
        )
        self.assertEqual([url for _, url, _, _ in self.asked[1:]], ["https://api.deno.com/v2/revisions/rev1"] * 2)
        for _, url, headers, _ in self.asked:
            self.assertTrue(url.startswith("https://api.deno.com/v2/"))
            self.assertEqual(headers["Authorization"], "Bearer deno-token")
        self.assertEqual(self.now, deno.EVERY)

    def test_the_app_is_one_segment_of_the_path(self):
        self.answers = [(200, {"id": "rev1"}), (200, {"status": "succeeded"})]
        self.assertEqual(self.deployed("../orgs"), "")
        self.assertEqual(self.asked[0][1], "https://api.deno.com/v2/apps/..%2Forgs/deploy")

    def test_a_revision_that_does_not_start_stops_the_deploy(self):
        self.answers = [(200, {"id": "rev1"}), (200, {"status": "failed", "failure_reason": "build", "failure_detail": "no entrypoint"})]
        with self.assertRaises(SystemExit) as stopped:
            self.deployed()
        self.assertEqual(str(stopped.exception), "the revision rev1 did not start: build no entrypoint")

    def test_a_revision_still_building_after_its_time_stops_the_deploy(self):
        self.answers = [(200, {"id": "rev1"})] + [(200, {"status": "building"})] * (deno.BUILT // deno.EVERY + 1)
        with self.assertRaises(SystemExit) as stopped:
            self.deployed()
        self.assertEqual(str(stopped.exception), f"the revision rev1 had not started after {deno.BUILT} seconds")

    def test_a_refusal_is_said_without_the_token(self):
        self.answers = [(403, {"code": "forbidden"})]
        with self.assertRaises(SystemExit) as stopped:
            self.deployed()
        said = str(stopped.exception)
        self.assertEqual(said, 'Deno Deploy answered POST /apps/herald-app/deploy with 403: {"code": "forbidden"}')
        self.assertNotIn("deno-token", said)

    def test_an_answer_naming_no_revision_stops_the_deploy(self):
        for named in ({}, {"id": 1}, {"id": ""}, {"id": "../apps/other"}, {"id": "rev1?x"}, {"id": "r" * 129}):
            self.answers = [(200, named)]
            with self.assertRaises(SystemExit) as stopped:
                self.deployed()
            self.assertEqual(str(stopped.exception), "Deno Deploy named no revision", named)
        self.assertEqual(len(self.asked), 6)


if __name__ == "__main__":
    unittest.main()
