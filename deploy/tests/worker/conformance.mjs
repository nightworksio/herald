import { DurableObject } from "cloudflare:workers";
import wasm from "../pkg-conformance/herald_wasm_bg.wasm";
import init, { answer, conformance, d1Conformance, objectConformance, reachedConformance } from "../pkg-conformance/herald_wasm.js";

const refusing = {
  transaction() {
    return Promise.reject(new Error("the database refused"));
  },
};

async function conforms(suite) {
  await init({ module_or_path: wasm });
  try {
    await suite();
    return new Response("conforms");
  } catch (error) {
    return new Response(String(error?.message ?? error), { status: 500 });
  }
}

export class Kept extends DurableObject {
  async transaction(asked) {
    await init({ module_or_path: wasm });
    return answer(this.ctx.storage, asked);
  }

  async fetch(request) {
    if (new URL(request.url).pathname === "/refusing") return conforms(() => conformance(refusing));
    return conforms(() => objectConformance(this.ctx.storage));
  }
}

export default {
  fetch(request, env) {
    const path = new URL(request.url).pathname;
    if (path === "/d1") return conforms(() => d1Conformance(env.DB));
    if (path === "/reached") return conforms(() => reachedConformance(env.KEPT, "reached"));
    return env.KEPT.get(env.KEPT.idFromName("conformance")).fetch(request);
  },
};
