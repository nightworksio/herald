// The component on wasmtime and on Spin, and the service on Viceroy, each
// answering real requests: herald's health, its page at /, a round without and
// with its secret.
// An activity whose key lies on localtest.me, a public name whose addresses
// are 127.0.0.1 and ::1, shows what each reaches on others' behalf; localhost
// would be refused as a special-use name before any guard is asked. A key id
// names no port, so the key's listeners bind 443, which needs
// net.ipv4.ip_unprivileged_port_start at 443 or below.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { request } from "node:http";
import { connect as connectTo, createServer } from "node:net";
import { join, relative } from "node:path";
import { after, before, test } from "node:test";
import { FRONT, front } from "./front.mjs";

const SECRET = "local-round-secret";
const EGRESS = "deploy/tests/egress";
const SPIN = "deploy/spin";
const MANIFEST = "spin.toml";
const COMPONENT_SOURCE = /^source = "([^"]+)"$/m;
const PIECES = "deploy/tests/spin-postgres";
const PIECES_MANIFEST = "spin-postgres-pieces.toml";
const SOURCES = /^source = "([^"]+)"$/gm;
const SPIN_POSTGRES = "herald_wasi.wasm";
const WRITER_SECRET = "a-writer-secret-of-at-least-32-characters";
const KEY_PORT = 443;
const LOOPBACK = ["127.0.0.1", "::1"];
const COMPONENT = "../../component/herald_wasi.wasm";
const RUNTIME_CONFIG = "../../spin/runtime-config.toml";
const PEM_LABEL = ["PRIVATE", "KEY"].join(" ");
const KEY = [
  `-----BEGIN ${PEM_LABEL}-----`,
  Buffer.from(
    readFileSync("crates/herald-crypto/fixtures/rsa-2048-pkcs8.test.hex", "utf8").trim(),
    "hex",
  ).toString("base64"),
  `-----END ${PEM_LABEL}-----`,
].join("\n");
const ENV = {
  HERALD_ACTIVITYPUB_KEY: KEY,
  GITHUB_TOKEN: "local-token",
  GITHUB_REPOSITORY: "nightworksio/herald",
  HERALD_STORE_KEY: "local-store-key",
  HERALD_STORE_TOKEN: "local-store-token",
};
const started = [];

before(() => {
  const shipped = readFileSync(join(SPIN, MANIFEST), "utf8");
  const [, source] = shipped.match(COMPONENT_SOURCE) ?? [];
  assert.ok(source, `${SPIN}/${MANIFEST} names no component source`);
  const moved = relative(EGRESS, join(SPIN, source));
  writeFileSync(join(EGRESS, MANIFEST), shipped.replace(COMPONENT_SOURCE, `source = ${JSON.stringify(moved)}`));
  const pieced = readFileSync(join(SPIN, PIECES_MANIFEST), "utf8").replace(SOURCES, (_, source) => {
    const placed = source.endsWith(`/${SPIN_POSTGRES}`) ? SPIN_POSTGRES : relative(PIECES, join(SPIN, source));
    return `source = ${JSON.stringify(placed)}`;
  });
  writeFileSync(join(PIECES, MANIFEST), pieced);
});

after(() => started.forEach((child) => child.kill()));

async function up(base) {
  for (let tries = 0; tries < 120; tries += 1) {
    try {
      const answer = await fetch(`${base}/healthz`);
      if (answer.status) return;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
  }
  throw new Error(`${base} never answered`);
}

async function answers(base) {
  const health = await fetch(`${base}/healthz`);
  assert.equal(health.status, 200);
  assert.equal(await health.text(), "herald is up");
  assert.deepEqual(await front(await fetch(`${base}/`)), FRONT);
  const unheld = await fetch(`${base}/round/poll`, { method: "POST" });
  assert.equal(unheld.status, 401);
  for (const round of ["poll", "housekeep"]) {
    const held = await fetch(`${base}/round/${round}`, {
      method: "POST",
      headers: { authorization: `Bearer ${SECRET}` },
    });
    assert.equal(held.status, 200, round);
    assert.equal(await held.text(), "the round ran");
  }
}

function raw(port, text) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    const socket = connectTo(port, "127.0.0.1", () => socket.write(text));
    socket.on("data", (chunk) => chunks.push(chunk));
    socket.on("end", () => resolve(Buffer.concat(chunks).toString("latin1")));
    socket.on("error", reject);
  });
}

function run(command, args, cwd) {
  const child = spawn(command, args, { cwd, stdio: "inherit" });
  started.push(child);
}

function spinEnv() {
  return Object.entries(ENV).flatMap(([name, value]) => ["--env", `${name}=${value}`]);
}

function posted(port) {
  const body = "{}";
  const digest = createHash("sha256").update(body).digest("base64");
  return new Promise((resolve, reject) => {
    const asked = request(
      {
        host: "127.0.0.1",
        port,
        path: "/inbox",
        method: "POST",
        headers: {
          host: "herald.example",
          date: new Date().toUTCString(),
          digest: `SHA-256=${digest}`,
          signature: `keyId="https://localtest.me/actor",headers="(request-target) host date digest",signature="AAAA"`,
        },
      },
      (answer) => {
        answer.resume();
        answer.on("end", () => resolve(answer.statusCode));
      },
    );
    asked.on("error", reject);
    asked.end(body);
  });
}

function listening(address, connected) {
  return new Promise((resolve, reject) => {
    const listener = createServer((socket) => {
      connected();
      socket.destroy();
    });
    listener.once("error", (error) => {
      const held = spawnSync("ss", ["-Htanp", `sport = :${KEY_PORT}`], { encoding: "utf8" }).stdout;
      reject(new Error(`${error.message}; what holds the port: ${held || "nothing ss lists"}`));
    });
    listener.listen(KEY_PORT, address, () => resolve(listener));
  });
}

async function reachedLoopback(port) {
  let connections = 0;
  const listeners = [];
  try {
    for (const address of LOOPBACK) {
      listeners.push(await listening(address, () => (connections += 1)));
    }
    assert.equal(await posted(port), 401);
  } finally {
    listeners.forEach((listener) => listener.close());
  }
  return connections > 0;
}

test("the component refuses a name on others' behalf where nothing guards its host", async () => {
  run(
    "wasmtime",
    [
      "serve",
      "-Scli",
      "--addr=127.0.0.1:8104",
      "--dir=.",
      ...Object.entries(ENV).map(([name, value]) => `--env=${name}=${value}`),
      COMPONENT,
    ],
    EGRESS,
  );
  await up("http://127.0.0.1:8104");
  assert.equal(await reachedLoopback(8104), false);
});

test("Spin told it is guarded reaches a name resolving to loopback without its block", async () => {
  run(
    "spin",
    [
      "up",
      "--listen=127.0.0.1:8105",
      ...spinEnv(),
      "--env",
      "HERALD_EGRESS_GUARDED=true",
    ],
    EGRESS,
  );
  await up("http://127.0.0.1:8105");
  assert.equal(await reachedLoopback(8105), true);
});

test("Spin's shipped block refuses a name resolving to loopback", async () => {
  run(
    "spin",
    [
      "up",
      "--listen=127.0.0.1:8106",
      "--runtime-config-file",
      RUNTIME_CONFIG,
      ...spinEnv(),
      "--env",
      "HERALD_EGRESS_GUARDED=true",
    ],
    EGRESS,
  );
  await up("http://127.0.0.1:8106");
  assert.equal(await reachedLoopback(8106), false);
});

test("the component answers on wasmtime", async () => {
  run(
    "wasmtime",
    [
      "serve",
      "-Scli",
      "--addr=127.0.0.1:8101",
      "--dir=.",
      `--env=HERALD_ROUND_SECRET=${SECRET}`,
      "herald_wasi.wasm",
    ],
    "deploy/component",
  );
  await up("http://127.0.0.1:8101");
  await answers("http://127.0.0.1:8101");
});

test("the component says it is up from its config alone, before it opens a store", async () => {
  run(
    "wasmtime",
    ["serve", "-Scli", "--addr=127.0.0.1:8108", "--dir=.", `--env=HERALD_ROUND_SECRET=${SECRET}`, `../../component/herald_wasi.wasm`],
    "deploy/tests/uncomposed",
  );
  await up("http://127.0.0.1:8108");
  const health = await fetch("http://127.0.0.1:8108/healthz");
  assert.equal(health.status, 200);
  assert.equal(await health.text(), "herald is up");
  const mark = await fetch("http://127.0.0.1:8108/mark.png");
  assert.equal(mark.status, 200);
  assert.equal(mark.headers.get("content-type"), "image/png");
  const round = await fetch("http://127.0.0.1:8108/round/poll", {
    method: "POST",
    headers: { authorization: `Bearer ${SECRET}` },
  });
  assert.equal(round.status, 500);
  const head = await raw(8108, "HEAD /healthz HTTP/1.1\r\nHost: herald.example\r\nConnection: close\r\n\r\n");
  const [lines, rest] = head.split("\r\n\r\n");
  assert.match(lines, /^HTTP\/1\.1 200/);
  assert.doesNotMatch(lines, /content-length/i);
  assert.equal(rest, "");
});

test("the component keeps records in Spin's SQLite, its secret a Spin variable", async () => {
  run(
    "spin",
    ["up", "--listen=127.0.0.1:8102", "--variable", `herald_round_secret=${SECRET}`],
    "deploy/spin",
  );
  await up("http://127.0.0.1:8102");
  await answers("http://127.0.0.1:8102");
});

test("on Spin a variable comes before the environment, which gives what no variable holds", async () => {
  run(
    "spin",
    [
      "up",
      "--listen=127.0.0.1:8109",
      "--variable",
      `herald_round_secret=${SECRET}`,
      "--env",
      "HERALD_ROUND_SECRET=not-the-round-secret",
    ],
    "deploy/spin",
  );
  run("spin", ["up", "--listen=127.0.0.1:8110", "--env", `HERALD_ROUND_SECRET=${SECRET}`], "deploy/spin");
  await up("http://127.0.0.1:8109");
  await answers("http://127.0.0.1:8109");
  await up("http://127.0.0.1:8110");
  await answers("http://127.0.0.1:8110");
});

test("Spin's own SQLite and Postgres keep every record a store keeps", async () => {
  const url = process.env.HERALD_TEST_POSTGRES;
  assert.ok(url, "HERALD_TEST_POSTGRES names the Postgres database the suite runs over");
  run("spin", ["up", "--listen=127.0.0.1:8107", "--env", `HERALD_TEST_POSTGRES=${url}`], "deploy/tests/spin-conformance");
  await up("http://127.0.0.1:8107");
  for (const database of ["sqlite", "postgres"]) {
    const answer = await fetch(`http://127.0.0.1:8107/conformance/${database}`);
    assert.equal(await answer.text(), "conforms", database);
    assert.equal(answer.status, 200, database);
  }
});

test("on Spin without SQLite the writer keeps a secret in pieces, which herald joins until they are removed", async () => {
  const url = process.env.HERALD_TEST_POSTGRES;
  assert.ok(url, "HERALD_TEST_POSTGRES names the Postgres database herald keeps records in");
  const base = "http://127.0.0.1:8111";
  run(
    "spin",
    ["up", "--listen=127.0.0.1:8111", "--variable", `herald_pieces_secret=${WRITER_SECRET}`, "--env", `HERALD_POSTGRES_URL=${url}`],
    PIECES,
  );
  await up(base);
  const written = (method, value, token = WRITER_SECRET) =>
    fetch(`${base}/pieces/HERALD_ROUND_SECRET`, {
      method,
      headers: { authorization: `Bearer ${token}` },
      body: value,
    });
  const round = (secret) =>
    fetch(`${base}/round/poll`, { method: "POST", headers: { authorization: `Bearer ${secret}` } });
  const longer = "l".repeat(2500);
  const shorter = "s".repeat(1500);
  const unheld = await written("PUT", longer, "not-the-writer-secret-but-as-long-as-it");
  assert.equal(unheld.status, 401);
  assert.equal((await round(longer)).status, 401);
  const kept = await written("PUT", longer);
  assert.equal(await kept.text(), "HERALD_ROUND_SECRET is kept in 3 pieces");
  assert.equal(kept.status, 200);
  const ran = await round(longer);
  assert.equal(await ran.text(), "the round ran");
  assert.equal(ran.status, 200);
  const replaced = await written("PUT", shorter);
  assert.equal(await replaced.text(), "HERALD_ROUND_SECRET is kept in 2 pieces");
  assert.equal((await round(longer)).status, 401);
  assert.equal((await round(shorter)).status, 200);
  const removed = await written("DELETE");
  assert.equal(await removed.text(), "the pieces of HERALD_ROUND_SECRET are removed");
  assert.equal((await round(shorter)).status, 401);
});

test("the service answers on Viceroy, keeping records in its KV Store", async () => {
  run("viceroy", [
    "serve",
    "-C",
    "deploy/fastly/fastly.toml",
    "--addr=127.0.0.1:8103",
    "target/wasm32-wasip1/release/herald-fastly.wasm",
  ]);
  await up("http://127.0.0.1:8103");
  await answers("http://127.0.0.1:8103");
});
