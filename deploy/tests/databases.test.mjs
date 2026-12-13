import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { before, test } from "node:test";
import { postgres, sqlite } from "../databases.mjs";
import init, { sqlConformance } from "./pkg-conformance/herald_wasm.js";

before(async () => {
  await init({ module_or_path: await readFile(new URL("pkg-conformance/herald_wasm_bg.wasm", import.meta.url)) });
});

const said = (sql, params = []) => ({ sql, params });

async function directory(t) {
  const made = await mkdtemp(join(tmpdir(), "herald-databases-"));
  t.after(() => rm(made, { recursive: true, force: true }));
  return made;
}

test("a SQLite transaction waits for the lock no longer than it was given", async (t) => {
  const file = join(await directory(t), "herald.sqlite");
  const db = await sqlite(file, 300);
  const holder = new DatabaseSync(file);
  holder.exec("BEGIN IMMEDIATE");
  const started = performance.now();
  await assert.rejects(db.transaction([said("CREATE TABLE t (a INTEGER)")]), /locked/);
  assert.ok(performance.now() - started >= 290);
  holder.exec("COMMIT");
  holder.close();
  const answers = await db.transaction([
    said("CREATE TABLE t (a INTEGER)"),
    said("INSERT INTO t VALUES (?1), (?1)", [7]),
    said("SELECT a FROM t"),
  ]);
  assert.deepEqual(answers[1], { rows: [], changed: 2 });
  assert.deepEqual(answers[2].rows, [[7], [7]]);
});

test("a SQLite file passes the database suite", async (t) => {
  await assert.doesNotReject(sqlConformance(await sqlite(join(await directory(t), "herald.sqlite"), 300), "sqlite"));
});

test("a SQLite file is kept in write-ahead mode, as the native store keeps it", async (t) => {
  const file = join(await directory(t), "herald.sqlite");
  await sqlite(file, 300);
  const reader = new DatabaseSync(file);
  assert.equal(reader.prepare("PRAGMA journal_mode").get().journal_mode, "wal");
  reader.close();
});

test("a failed SQLite transaction answers its statement's error, even when the rollback fails", async (t) => {
  const db = await sqlite(join(await directory(t), "herald.sqlite"), 300);
  await assert.rejects(db.transaction([said("NOT SQL")]), /syntax error/);
  t.mock.method(console, "error", () => {});
  await assert.rejects(db.transaction([said("COMMIT"), said("NOT SQL")]), /syntax error/);
  assert.match(console.error.mock.calls[0].arguments[0], /the rollback after a failed transaction failed too/);
});

const url = process.env.HERALD_TEST_POSTGRES;

test("CI runs the Postgres tests against its Postgres service", () => {
  assert.ok(url || !process.env.CI, "HERALD_TEST_POSTGRES is not set");
});

const pg = () => import("pg");
const within = { connect: 5_000, statement: 30_000 };

test("a Postgres transaction answers each statement in order", { skip: !url }, async () => {
  const db = await postgres({ url, ...within }, pg);
  const answers = await db.transaction([
    said("CREATE TEMP TABLE t (a INTEGER) ON COMMIT DROP"),
    said("INSERT INTO t VALUES ($1), ($1)", [7]),
    said("SELECT a FROM t"),
  ]);
  assert.deepEqual(answers, [
    { rows: [], changed: 0 },
    { rows: [], changed: 2 },
    { rows: [[7], [7]], changed: 0 },
  ]);
  await assert.rejects(db.transaction([said("NOT SQL"), said("SELECT 1")]), /syntax error/);
});

test("a Postgres database passes the database suite", { skip: !url }, async () => {
  await assert.doesNotReject(sqlConformance(await postgres({ url, ...within }, pg), "postgres"));
});

test("a Postgres statement past its timeout is cancelled", { skip: !url }, async () => {
  const db = await postgres({ url, ...within, statement: 200 }, pg);
  await assert.rejects(db.transaction([said("SELECT pg_sleep(2)")]), /statement timeout/);
  const [answer] = await db.transaction([said("SELECT 1")]);
  assert.deepEqual(answer, { rows: [[1]], changed: 0 });
});

test("a Postgres answer not heard within its bound gives the connection up", { skip: !url }, async () => {
  const db = await postgres({ url, ...within, answer: 200 }, pg);
  await assert.rejects(db.transaction([said("SELECT pg_sleep(2)")]), /Query read timeout/);
  const [answer] = await db.transaction([said("SELECT 1")]);
  assert.deepEqual(answer, { rows: [[1]], changed: 0 });
});

test("a Postgres connection the database closed is made again", { skip: !url }, async (t) => {
  t.mock.method(console, "error", () => {});
  const db = await postgres({ url, ...within }, pg);
  const admin = await postgres({ url, ...within }, pg);
  const [[[pid]]] = (await db.transaction([said("SELECT pg_backend_pid()")])).map((answer) => answer.rows);
  await admin.transaction([said("SELECT count(pg_terminate_backend($1))", [pid])]);
  let answered;
  for (let tries = 0; tries < 100 && !answered; tries += 1) {
    answered = await db.transaction([said("SELECT pg_backend_pid()")]).catch(() => undefined);
    if (!answered) await new Promise((resolve) => setTimeout(resolve, 20));
  }
  assert.ok(answered, "the closed connection was never made again");
  assert.notEqual(answered[0].rows[0][0], pid);
});
