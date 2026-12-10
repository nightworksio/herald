import { connect } from "cloudflare:sockets";
import { DurableObject } from "cloudflare:workers";
import module from "../pkg/herald_wasm_bg.wasm";
import { Herald, answered, composeOnce, envHost, fetching, load, rounds, said, webStream } from "../host.mjs";
import files from "./files.mjs";
import { d1, transacted } from "./sql.mjs";
import config from "./herald.toml";

function socket(webSocket) {
  const frames = [];
  const waiting = [];
  const heard = (frame) => (waiting.length ? waiting.shift()(frame) : frames.push(frame));
  webSocket.addEventListener("message", (event) => heard({ text: String(event.data) }));
  webSocket.addEventListener("close", (event) => heard({ closed: event.code || null }));
  webSocket.addEventListener("error", () => heard({ closed: null }));
  webSocket.accept();
  return {
    async send(text) {
      webSocket.send(text);
    },
    receive() {
      return frames.length ? Promise.resolve(frames.shift()) : new Promise((resolve) => waiting.push(resolve));
    },
  };
}

const sockets = {
  async open(url) {
    const answer = await fetch(url.replace(/^wss:/, "https:"), { headers: { Upgrade: "websocket" } });
    if (!answer.webSocket) throw new Error(`${new URL(url).host} answered ${answer.status}, not a WebSocket`);
    return socket(answer.webSocket);
  },
};

const TRANSPORTS = { tls: "on", starttls: "starttls", plain: "off" };

const streams = {
  async open(host, port, tls, timeout) {
    const socket = connect({ hostname: host, port }, { secureTransport: TRANSPORTS[tls] });
    await socket.opened;
    return webStream(socket, (plain) => plain.startTls(), timeout);
  },
};

function bound(env, at) {
  const binding = env[at.binding];
  if (!binding) throw new Error(`the Worker has no binding ${at.binding}`);
  return binding;
}

function reached(objects, name) {
  return { transaction: (statements) => objects.get(objects.idFromName(name)).transaction(statements) };
}

function host(env, storage) {
  return envHost(env, {
    by: "a Worker",
    fetch: fetching(),
    streams,
    ai: (binding) => bound(env, { binding }),
    sql: {
      d1: (at) => d1(bound(env, at)),
      "durable-object": (at) => storage ?? reached(bound(env, at), at.object),
    },
  });
}

function compose(env, storage) {
  return load(module).then(() => Herald.compose(host(env, storage), config, files, "worker"));
}

const composed = composeOnce(compose);

const HOLD_AGAIN = 60_000;

const WOKEN = "herald_woken";

function woken(sql) {
  sql.exec(`CREATE TABLE IF NOT EXISTS ${WOKEN} (id TEXT NOT NULL)`);
  return sql.exec(`SELECT id FROM ${WOKEN}`).toArray()[0]?.id;
}

function object(env, binding, name) {
  const objects = bound(env, { binding });
  return objects.get(objects.idFromName(name));
}

function waker(env) {
  return object(env, env.HERALD_WAKE_BINDING ?? "HERALD", env.HERALD_WAKE_OBJECT ?? "merge");
}

export default {
  async fetch(request, env, ctx) {
    return answered(
      await composed(env),
      request,
      (work) => ctx.waitUntil(work),
      async () => waker(env).wake(),
    );
  },

  async scheduled(event, env, ctx) {
    const housekeeping = event.cron === env.HERALD_HOUSEKEEP_CRON;
    ctx.waitUntil(rounds(await composed(env), [housekeeping ? "housekeep" : "poll"]));
    const holder = env[env.HERALD_SESSIONS_BINDING ?? "HERALD"];
    if (holder) ctx.waitUntil(holder.get(holder.idFromName(env.HERALD_SESSIONS_OBJECT ?? "herald")).hold());
  },
};

export class HeraldObject extends DurableObject {
  hold() {
    this.holding ??= compose(this.env, this)
      .then((herald) => herald.hold(sockets))
      .catch(console.error)
      .finally(() => {
        this.holding = undefined;
      });
    return this.ctx.storage.setAlarm(Date.now() + HOLD_AGAIN);
  }

  async wake() {
    const sql = this.ctx.storage.sql;
    woken(sql);
    this.ctx.storage.transactionSync(() => {
      sql.exec(`DELETE FROM ${WOKEN}`);
      sql.exec(`INSERT INTO ${WOKEN} (id) VALUES (?)`, crypto.randomUUID());
    });
    if ((await this.ctx.storage.getAlarm()) === null) await this.ctx.storage.setAlarm(Date.now());
  }

  async alarm() {
    const sql = this.ctx.storage.sql;
    const woke = woken(sql);
    if (woke === undefined) return this.hold();
    this.waking ??= compose(this.env);
    said(await (await this.waking).wake());
    sql.exec(`DELETE FROM ${WOKEN} WHERE id = ?`, woke);
  }

  transaction(statements) {
    return transacted(this.ctx.storage, statements);
  }
}
