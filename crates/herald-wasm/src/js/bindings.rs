use js_sys::{Array, Promise, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const HOST: &str = r#"
/** A database a host offers, as herald asks for it. */
export type SqlAt =
  | { kind: "sqlite"; file: string }
  | { kind: "postgres"; url: string }
  | { kind: "d1"; binding: string }
  | { kind: "durable-object"; binding: string; object: string };

/** A key-value store a host offers, as herald asks for it. */
export type KvAt =
  | { kind: "deno-kv"; path?: string }
  | { kind: "fastly-kv"; store: string };

/** One request herald sends. The host follows no redirect, reads at most `most` bytes of the body, and, where `public` is set, refuses a host that resolves to an address off the public internet. */
export interface HeraldRequest {
  method: string;
  url: string;
  headers: [string, string][];
  body: Uint8Array;
  most: number;
  public: boolean;
}

/** What a host answered a request with. */
export interface HeraldResponse {
  status: number;
  headers: [string, string][];
  body: Uint8Array;
}

/** A database: runs statements in one transaction, all or none. */
export interface HeraldSql {
  transaction(
    statements: { sql: string; params: (null | number | bigint | string)[] }[],
  ): Promise<{ rows: unknown[][]; changed: number }[]>;
}

/** A D1 database, as a Worker's binding offers it. */
export interface HeraldD1 {
  prepare(sql: string): { bind(...values: unknown[]): unknown };
  batch(statements: unknown[]): Promise<unknown[]>;
}

/** A Durable Object's SQLite storage: in the object, its `ctx.storage`; in the Worker, the binding of the object's namespace, whose `transaction` method answers with `answer`. */
export type HeraldObjectSql = { storage: unknown } | { namespace: unknown };

/** A Deno KV store, as `Deno.openKv` or the `@deno/kv` package's `openKv` answers it. */
export interface HeraldKv {
  get(key: string[]): Promise<{ key: string[]; value: unknown; versionstamp: string | null }>;
  atomic(): HeraldKvAtomic;
  list(selector: { prefix: string[] }): AsyncIterator<{ key: string[]; value: unknown; versionstamp: string }>;
}

/** One atomic write to a Deno KV store, committed if every check holds. */
export interface HeraldKvAtomic {
  check(check: { key: string[]; versionstamp: string | null }): HeraldKvAtomic;
  set(key: string[], value: Uint8Array): HeraldKvAtomic;
  delete(key: string[]): HeraldKvAtomic;
  commit(): Promise<{ ok: true; versionstamp: string } | { ok: false }>;
}

/** One WebSocket connection herald holds, carrying text frames. */
export interface HeraldSocket {
  send(text: string): Promise<void>;
  /** The next text frame, or how the connection closed: its code, or null where it was lost with none. */
  receive(): Promise<{ text: string } | { closed: number | null }>;
}

/** What opens the WebSocket connections herald's sessions hold. */
export interface HeraldSockets {
  open(url: string): Promise<HeraldSocket>;
}

/** One TCP connection herald opens to send email by SMTP. */
export interface HeraldStream {
  /** Writes `bytes`. */
  write(bytes: Uint8Array): Promise<void>;
  /** The bytes received next, or null where the other side closed the connection. */
  read(): Promise<Uint8Array | null>;
  /** Upgrades the connection to TLS in place, the certificate verified against the host it was opened to. */
  startTls(): Promise<void>;
  /** Closes the connection. */
  close(): void;
}

/** What opens the TCP connections herald sends email by SMTP over: to `host` at `port`, with TLS from the first byte where `tls` is "tls", plain to be upgraded where it is "starttls", and plain where it is "plain"; each read and write rejected after `timeout` milliseconds. */
export interface HeraldStreams {
  open(host: string, port: number, tls: "tls" | "starttls" | "plain", timeout: number): Promise<HeraldStream>;
}

/** A model a host runs beside herald, such as a Worker's Workers AI binding. */
export interface HeraldAi {
  /** What `model` answers `inputs`. */
  run(model: string, inputs: unknown): Promise<unknown>;
}

/** What a JavaScript host gives herald. */
export interface HeraldHost {
  /** The variables the host sets, by name. */
  vars: Record<string, string>;
  /** The secret named `name`, or undefined where it is not set. */
  secret(name: string): string | undefined | Promise<string | undefined>;
  /** The response to one request. */
  fetch(request: HeraldRequest): Promise<HeraldResponse>;
  /** The database at `at`: the D1 binding itself where `at` is D1, and a Durable Object's storage where it is one; rejects where the host offers none. */
  sql?(at: SqlAt): Promise<HeraldSql | HeraldD1 | HeraldObjectSql>;
  /** The key-value store at `at`; rejects where the host offers none. */
  kv?(at: KvAt): Promise<HeraldKv>;
  /** The models the binding `binding` runs; throws where the host has no such binding. */
  ai?(binding: string): HeraldAi;
  /** The TCP connections it opens, where it opens any. */
  streams?: HeraldStreams;
}
"#;

#[wasm_bindgen]
extern "C" {
    /// What a JavaScript host gives herald.
    #[wasm_bindgen(typescript_type = "HeraldHost")]
    #[derive(Clone)]
    pub type HostObject;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn vars(this: &HostObject) -> JsValue;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn secret(this: &HostObject, name: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn fetch(this: &HostObject, request: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn sql(this: &HostObject, at: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn kv(this: &HostObject, at: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn ai(this: &HostObject, binding: &str) -> Result<AiObject, JsValue>;

    #[wasm_bindgen(method, getter)]
    pub(crate) fn streams(this: &HostObject) -> JsValue;

    #[wasm_bindgen(typescript_type = "HeraldStreams")]
    #[derive(Clone)]
    pub(crate) type StreamsObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn open(
        this: &StreamsObject,
        host: &str,
        port: u16,
        tls: &str,
        timeout: f64,
    ) -> Result<Promise, JsValue>;

    #[derive(Clone)]
    pub(crate) type StreamObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn write(this: &StreamObject, bytes: &Uint8Array) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn read(this: &StreamObject) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = startTls)]
    pub(crate) fn start_tls(this: &StreamObject) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn close(this: &StreamObject) -> Result<JsValue, JsValue>;

    #[derive(Clone)]
    pub(crate) type AiObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn run(this: &AiObject, model: &str, inputs: &JsValue) -> Result<Promise, JsValue>;

    #[derive(Clone)]
    pub(crate) type SqlObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn transaction(this: &SqlObject, statements: &Array) -> Result<Promise, JsValue>;

    #[wasm_bindgen(typescript_type = "HeraldSockets")]
    #[derive(Clone)]
    pub type SocketsObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn open(this: &SocketsObject, url: &str) -> Result<Promise, JsValue>;

    #[derive(Clone)]
    pub(crate) type SocketObject;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn send(this: &SocketObject, text: &str) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn receive(this: &SocketObject) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_name = setTimeout)]
    pub(crate) fn set_timeout(handler: &js_sys::Function, milliseconds: f64) -> JsValue;

    #[wasm_bindgen(js_namespace = console, js_name = log)]
    pub(crate) fn log(line: &str);

    pub(crate) type Subtle;

    #[wasm_bindgen(method, catch, js_name = importKey)]
    pub(crate) fn import_key(
        this: &Subtle,
        format: &str,
        data: &JsValue,
        algorithm: &JsValue,
        extractable: bool,
        usages: &Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = exportKey)]
    pub(crate) fn export_key(
        this: &Subtle,
        format: &str,
        key: &JsValue,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn sign(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn verify(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        signature: &Uint8Array,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = deriveKey)]
    pub(crate) fn derive_key(
        this: &Subtle,
        algorithm: &JsValue,
        base: &JsValue,
        derived: &JsValue,
        extractable: bool,
        usages: &Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn encrypt(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    pub(crate) fn decrypt(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;
}
