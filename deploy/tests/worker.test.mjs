import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Miniflare } from "miniflare";
import { FRONT, front } from "./front.mjs";

const DEPLOY = new URL("../", import.meta.url).pathname;
const COMPATIBLE = "2026-07-01";
const NAME = "herald";
const SECRET = "local-round-secret";
const HOUSEKEEP = "17 * * * *";
const POLL = "*/5 * * * *";
const APPLICATION = "1200000000000000001";
const interacting = (store) => `version = 1
[store]
kind = "${store}"
[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[destinations.discord.interactions]
application = "${APPLICATION}"
key = { env = "HERALD_DISCORD_PUBLIC_KEY" }
via = "http"
guild = "1200000000000000002"
commands = ["latest"]
`;
const D1 = 'version = 1\n[store]\nkind = "d1"\n[sources.news]\nkind = "feed"\nurl = "https://feed.invalid/feed.xml"\n';
const POLLED = /^news: stopped: https:\/\/feed\.invalid\/feed\.xml broke off before it answered: .*\. The next poll asks again\. 1 of its polls in a row failed; the run fails once 3 do\.\n$/;

const TYPES = { mjs: "esm", js: "esm", toml: "text", wasm: "wasm" };

function run(paths, { written = {}, env, exports, ...rest }) {
  const modules = Object.fromEntries(
    paths.map((path) => {
      const type = TYPES[path.split(".").at(-1)];
      const contents = written[path] ?? readFileSync(`${DEPLOY}${path}`, type === "wasm" ? undefined : "utf8");
      return [path, { type, contents }];
    }),
  );
  return new Miniflare({
    cf: false,
    ...rest,
    workers: [
      {
        config: {
          name: NAME,
          compatibilityDate: COMPATIBLE,
          manifest: { mainModule: paths[0], modulesRoot: DEPLOY, modules },
          env,
          exports: Object.fromEntries(exports.map((name) => [name, { type: "durable-object", storage: "sqlite" }])),
        },
      },
    ],
  });
}

const object = (exportName) => ({ type: "durable-object", worker: NAME, exportName });
const database = (id) => ({ type: "d1", id });

function shipped(config, { bindings = {}, sessions = "HERALD" } = {}) {
  const said = { out: "" };
  const variables = { HERALD_HOUSEKEEP_CRON: HOUSEKEEP, HERALD_ROUND_SECRET: SECRET, ...bindings };
  const worker = run(
    ["worker/worker.mjs", "worker/files.mjs", "worker/herald.toml", "host.mjs", "pkg/herald_wasm.js", "pkg/herald_wasm_bg.wasm"],
    {
      written: { "worker/herald.toml": config },
      env: {
        HERALD_DB: database("HERALD_DB"),
        ...(sessions && { [sessions]: object("HeraldObject") }),
        ...Object.fromEntries(Object.entries(variables).map(([name, value]) => [name, { type: "text", value }])),
      },
      exports: sessions ? ["HeraldObject"] : [],
      unsafeInspectDurableObjects: true,
      handleStructuredLogs: ({ message }) => (said.out += `${message}\n`),
    },
  );
  return { worker, said };
}

async function within(worker, check) {
  try {
    await check();
  } finally {
    await worker.dispose();
  }
}

async function ran(worker, round) {
  return worker.dispatchFetch(`http://localhost/round/${round}`, {
    method: "POST",
    headers: { authorization: `Bearer ${SECRET}` },
  });
}

async function heard(said, pattern) {
  for (let tries = 0; tries < 100 && !pattern.test(said.out); tries += 1) {
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  assert.match(said.out, pattern);
}

test("a Durable Object's own SQLite storage keeps every record a store keeps, and it and D1 pass the database suite", async () => {
  const worker = run(
    ["tests/worker/conformance.mjs", "tests/pkg-conformance/herald_wasm.js", "tests/pkg-conformance/herald_wasm_bg.wasm"],
    { env: { KEPT: object("Kept"), DB: database("DB") }, exports: ["Kept"] },
  );
  await within(worker, async () => {
    const answered = await worker.dispatchFetch("http://localhost/");
    assert.equal(await answered.text(), "conforms");
    assert.equal(answered.status, 200);
    for (const database of ["reached", "d1"]) {
      const suite = await worker.dispatchFetch(`http://localhost/${database}`);
      assert.equal(await suite.text(), "conforms", database);
      assert.equal(suite.status, 200, database);
    }
    const refused = await worker.dispatchFetch("http://localhost/refusing");
    assert.equal(await refused.text(), "the store could not be reached: the database refused");
    assert.equal(refused.status, 500);
  });
});

test("the Worker answers, keeping its records in D1 through one batch per transaction", async () => {
  const { worker } = shipped(D1);
  await within(worker, async () => {
    const health = await worker.dispatchFetch("http://localhost/healthz");
    assert.equal(health.status, 200);
    assert.equal(await health.text(), "herald is up");
    assert.deepEqual(await front(await worker.dispatchFetch("http://localhost/")), FRONT);
    const unheld = await worker.dispatchFetch("http://localhost/round/housekeep", { method: "POST" });
    assert.equal(unheld.status, 401);
    const held = await ran(worker, "housekeep");
    assert.equal(held.status, 200);
    assert.equal(await held.text(), "the round ran");
    const db = await worker.getD1Database("HERALD_DB");
    assert.deepEqual(await db.prepare("SELECT layout FROM herald_meta").all().then((found) => found.results), [{ layout: 2 }]);
  });
});

test("the Worker keeps its records in its Durable Object's SQLite storage, reached through the object", async () => {
  const { worker } = shipped('version = 1\n[store]\nkind = "durable-object"\n');
  await within(worker, async () => {
    const held = await ran(worker, "housekeep");
    assert.equal(held.status, 200);
    assert.equal(await held.text(), "the round ran");
    const storage = await worker.unsafeGetDurableObjectStorage(NAME, "HeraldObject", { name: "herald" });
    assert.deepEqual(await storage.exec("SELECT layout FROM herald_meta"), [{ layout: 2 }]);
  });
});

function discord(store) {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const key = publicKey.export({ format: "der", type: "spki" }).subarray(-32).toString("hex");
  const { worker } = shipped(interacting(store), { bindings: { HERALD_DISCORD_PUBLIC_KEY: key, HERALD_DISCORD_TOKEN: "bot-token" } });
  const stamp = String(Math.floor(Date.now() / 1000));
  const ping = (id) => JSON.stringify({ id, application_id: APPLICATION, type: 1, token: "t", version: 1 });
  const posted = (body, signed = body) =>
    worker.dispatchFetch("http://localhost/interactions/discord", {
      method: "POST",
      headers: {
        "content-type": "application/json",
        "x-signature-ed25519": sign(null, Buffer.from(stamp + signed), privateKey).toString("hex"),
        "x-signature-timestamp": stamp,
      },
      body,
    });
  return { worker, ping, posted };
}

for (const store of ["durable-object", "d1"]) {
  test(`each request reaches a ${store} store anew, so Discord's endpoint check passes on every request after the first`, async () => {
    const { worker, ping, posted } = discord(store);
    await within(worker, async () => {
      for (const id of ["1200000000000000003", "1200000000000000004"]) {
        const forged = await posted(ping(id), "{}");
        assert.equal(await forged.text(), "herald does not take this request");
        assert.equal(forged.status, 401);
        const answered = await posted(ping(id));
        assert.equal(await answered.text(), '{"type":1}');
        assert.equal(answered.status, 200);
        assert.equal(answered.headers.get("content-type"), "application/json");
      }
    });
  });

  test(`requests that reach a fresh isolate at once are each answered, over a ${store} store`, async () => {
    const { worker, ping, posted } = discord(store);
    await within(worker, async () => {
      const ids = Array.from({ length: 12 }, (_, nth) => `${1200000000000000003n + BigInt(nth)}`);
      const answers = await Promise.all(ids.map((id) => posted(ping(id)).then(async (answer) => [answer.status, await answer.text()])));
      assert.deepEqual(answers, ids.map(() => [200, '{"type":1}']));
    });
  });
}

test("a cron runs the round it names, and each holds the sessions on the object herald keeps them on", async () => {
  const { worker, said } = shipped(D1);
  await within(worker, async () => {
    const scheduled = await worker.getWorker();
    const housekept = await scheduled.scheduled({ cron: HOUSEKEEP });
    assert.equal(housekept.outcome, "ok");
    const sessions = await worker.getDurableObjectNamespace("HERALD");
    assert.deepEqual(await worker.listDurableObjectIds("HeraldObject", NAME), [sessions.idFromName("herald").toString()]);
    assert.equal(said.out, "");
    const polled = await scheduled.scheduled({ cron: POLL });
    assert.equal(polled.outcome, "ok");
    await heard(said, POLLED);
  });
});

test("the sessions are held on the binding and object the variables name, and without one the rounds run alone", async () => {
  const named = shipped(D1, {
    bindings: { HERALD_SESSIONS_BINDING: "SESSIONS", HERALD_SESSIONS_OBJECT: "held" },
    sessions: "SESSIONS",
  });
  await within(named.worker, async () => {
    const scheduled = await named.worker.getWorker();
    assert.equal((await scheduled.scheduled({ cron: POLL })).outcome, "ok");
    const sessions = await named.worker.getDurableObjectNamespace("SESSIONS");
    assert.deepEqual(await named.worker.listDurableObjectIds("HeraldObject", NAME), [sessions.idFromName("held").toString()]);
    await heard(named.said, POLLED);
  });
  const alone = shipped(D1, { sessions: null });
  await within(alone.worker, async () => {
    const scheduled = await alone.worker.getWorker();
    assert.equal((await scheduled.scheduled({ cron: POLL })).outcome, "ok");
    await heard(alone.said, POLLED);
  });
});

test("a webhook's wake runs in the alarm of an object of its own, and the sessions' object is left alone", async () => {
  const { worker } = shipped(D1);
  await within(worker, async () => {
    const objects = await worker.getDurableObjectNamespace("HERALD");
    await objects.get(objects.idFromName("merge")).wake();
    const storage = await worker.unsafeGetDurableObjectStorage(NAME, "HeraldObject", { name: "merge" });
    const waiting = async () => (await storage.exec("SELECT id FROM herald_woken")).length;
    for (let tries = 0; tries < 100 && (await waiting()) > 0; tries += 1) {
      await new Promise((resolve) => setTimeout(resolve, 20));
    }
    assert.equal(await waiting(), 0, "the alarm took the wake its object kept");
    assert.deepEqual(await worker.listDurableObjectIds("HeraldObject", NAME), [objects.idFromName("merge").toString()]);
  });
});
