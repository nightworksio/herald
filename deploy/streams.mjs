import { connect as plainly, isIP } from "node:net";
import { connect as securely } from "node:tls";
import { within } from "./host.mjs";

function reading(socket) {
  const chunks = [];
  const waiting = [];
  let ended;
  const settle = () => {
    for (let next = waiting.shift(); next; next = waiting.shift()) {
      if (chunks.length) next.resolve(chunks.shift());
      else if (ended?.error) next.reject(ended.error);
      else if (ended) next.resolve(null);
      else {
        waiting.unshift(next);
        return;
      }
    }
  };
  const data = (chunk) => {
    chunks.push(new Uint8Array(chunk));
    settle();
  };
  const end = () => {
    ended ??= {};
    settle();
  };
  const error = (failed) => {
    ended ??= { error: failed };
    settle();
  };
  socket.on("data", data).on("end", end).on("close", end).on("error", error);
  return {
    pending: () => chunks.length > 0,
    read: () =>
      new Promise((resolve, reject) => {
        waiting.push({ resolve, reject });
        settle();
      }),
    detach() {
      socket.off("data", data).off("end", end).off("close", end).off("error", error);
      socket.pause();
    },
  };
}

function bounded(socket, host, port, timeout) {
  socket.setTimeout(timeout, () => socket.destroy(new Error(`${host}:${port} was silent for ${timeout} ms`)));
  return socket;
}

function connected(socket, event) {
  return new Promise((resolve, reject) => {
    socket.once(event, () => {
      socket.off("error", reject);
      resolve(socket);
    });
    socket.once("error", reject);
  });
}

export function nodeStreams() {
  return {
    async open(host, port, tls, timeout) {
      const named = isIP(host) ? {} : { servername: host };
      const opened =
        tls === "tls"
          ? await connected(bounded(securely({ host, port, ...named }), host, port, timeout), "secureConnect")
          : await connected(bounded(plainly({ host, port }), host, port, timeout), "connect");
      let socket = opened;
      let reader = reading(socket);
      let deadline = Date.now() + timeout;
      return {
        write(bytes) {
          deadline = Date.now() + timeout;
          return new Promise((resolve, reject) => socket.write(bytes, (failed) => (failed ? reject(failed) : resolve())));
        },
        read: () => within(reader.read(), timeout, "a reply", Math.max(0, deadline - Date.now())),
        async startTls() {
          if (reader.pending()) throw new Error(`${host}:${port} sent more before TLS began`);
          reader.detach();
          socket = await connected(bounded(securely({ socket, host, ...named }), host, port, timeout), "secureConnect");
          reader = reading(socket);
        },
        close() {
          socket.destroy();
        },
      };
    },
  };
}
