use std::time::Duration;

use herald_ports::{Opening, UNSTREAMED};
use lunarlight_socket::{
    Dial, Dialer as _, DynWebSocket, Handshake, Received, Stream as _, WebSocket as _,
    WebSockets as _,
};

use super::super::bindings::StreamsObject;
use super::super::sessions::JsSockets;
use super::super::streams::{AHEAD, HELD, JsStreams};
use super::*;

#[wasm_bindgen(inline_js = r#"
export function upgrading() {
  const listeners = {};
  const socket = {
    accept() {},
    addEventListener(type, listener) {
      listeners[type] = listener;
    },
    removeEventListener(type) {
      delete listeners[type];
    },
    send(data) {
      queueMicrotask(() => listeners.message?.({ data: `echo ${data}` }));
    },
    close(code) {
      queueMicrotask(() => listeners.close?.({ code }));
    },
  };
  const fetched = globalThis.fetch;
  const asked = [];
  globalThis.fetch = (request) => {
    asked.push(request.url);
    if (request.url.includes("slow")) return new Promise(() => {});
    return Promise.resolve({ status: 101, headers: new Headers(), webSocket: socket });
  };
  return {
    asked,
    restore() {
      globalThis.fetch = fetched;
    },
  };
}
"#)]
extern "C" {
    fn upgrading() -> JsValue;
}

fn restored(upgrade: &JsValue) {
    let restore = member(upgrade, "restore").unchecked_into::<js_sys::Function>();
    restore.call0(&JsValue::NULL).unwrap();
}

fn sockets(silence: Duration) -> JsSockets {
    let connect = js_sys::Function::new_no_args("throw new Error('no stream here')");
    JsSockets::under(["discord.gg", "slack.com"], silence, connect).unwrap()
}

async fn socket_at(sockets: &JsSockets, url: &str) -> Result<Box<dyn DynWebSocket>, HttpError> {
    sockets.open(Handshake::new(url)).await
}

#[wasm_bindgen_test]
async fn a_session_s_socket_opens_under_its_domains_through_the_worker_s_fetch_and_carries_text() {
    let upgrade = upgrading();
    let opened = sockets(Duration::from_secs(5));
    let refused = socket_at(&opened, "wss://evil.example/?ticket=1").await;
    assert!(matches!(refused, Err(error) if error.unanswered() == UnansweredKind::Refused));
    let mut socket = socket_at(&opened, "wss://gateway.discord.gg/?v=10")
        .await
        .unwrap();
    socket.send(SecretText::plain("hello")).await.unwrap();
    assert_eq!(
        socket.receive().await,
        Ok(Received::Text("echo hello".to_owned()))
    );
    assert_eq!(socket.ping().await, Ok(false));
    socket.close(4000).await;
    assert_eq!(
        strings_of(&member(&upgrade, "asked")),
        ["https://gateway.discord.gg/?v=10"]
    );
    restored(&upgrade);
}

#[wasm_bindgen_test]
async fn a_session_s_socket_that_does_not_open_within_its_silence_is_given_up_on() {
    let upgrade = upgrading();
    let opened = sockets(Duration::from_millis(20));
    let slow = socket_at(&opened, "wss://slow.discord.gg/").await;
    assert!(matches!(slow, Err(error) if error.unanswered() == UnansweredKind::TimedOut));
    restored(&upgrade);
}

#[wasm_bindgen(inline_js = r#"
export function streams(log) {
  return {
    async open(host, port, tls, timeout) {
      if (host.includes("down")) throw new Error("down");
      log.push(`open ${host}:${port} ${tls} ${timeout}`);
      const reads = [new TextEncoder().encode("220 ready"), undefined, null];
      return {
        async write(bytes) {
          log.push(`write ${new TextDecoder().decode(bytes)}`);
        },
        async read() {
          if (!reads.length) throw new Error("gone");
          return reads.shift();
        },
        async startTls() {
          log.push("tls");
        },
        close() {
          log.push("closed");
        },
      };
    },
  };
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = streams)]
    fn streams_of(log: &Array) -> StreamsObject;
}

fn dial(host: &str, port: u16, opening: Opening) -> Dial {
    opening.dial(host, port).unwrap()
}

#[wasm_bindgen_test]
async fn a_connection_is_opened_as_its_opening_names_it_carries_bytes_and_closes_once_dropped() {
    let log = Array::new();
    let opened = JsStreams {
        opener: send_wrapper::SendWrapper::new(streams_of(&log)),
        timeout: 1_500.0,
    };
    assert!(matches!(
        opened.dial(dial("down.example.org", 465, Opening::Tls)).await,
        Err(error) if error.unanswered() == UnansweredKind::Unconnected
    ));
    let mut held = dial("smtp.example.org", 465, Opening::Tls);
    held.addresses = Some(Vec::new());
    assert_eq!(
        opened.dial(held).await.err(),
        Some(HttpError::new(
            UnansweredKind::Refused,
            &SecretText::plain("smtp.example.org:465"),
            HELD
        ))
    );
    for opening in [Opening::Tls, Opening::Plain] {
        let stream = opened
            .dial(dial("smtp.example.org", 25, opening))
            .await
            .unwrap();
        assert_eq!(stream.secured(), opening == Opening::Tls);
    }
    let mut stream = opened
        .dial(dial("smtp.example.org", 587, Opening::StartTls))
        .await
        .unwrap();
    let mut buffer = [0; 4];
    assert_eq!(stream.read(&mut buffer).await, Ok(4));
    assert_eq!(&buffer, b"220 ");
    assert_eq!(
        stream.start_tls().await,
        Err(HttpError::new(
            UnansweredKind::Broken,
            &SecretText::plain("smtp.example.org:587"),
            AHEAD
        ))
    );
    let mut rest = [0; 64];
    assert_eq!(stream.read(&mut rest).await, Ok(5));
    assert_eq!(&rest[..5], b"ready");
    assert_eq!(stream.read(&mut []).await, Ok(0));
    stream
        .write(SecretText::plain("AUTH ").and_secret(Secret::named("SMTP_PASSWORD", "value")))
        .await
        .unwrap();
    assert!(!stream.secured());
    stream.start_tls().await.unwrap();
    assert!(stream.secured());
    assert_eq!(stream.read(&mut rest).await, Ok(0));
    assert_eq!(stream.read(&mut rest).await, Ok(0));
    assert!(matches!(
        stream.read(&mut rest).await,
        Err(error) if error.unanswered() == UnansweredKind::Broken
    ));
    stream.close().await;
    drop(stream);
    assert_eq!(
        strings_of(&log),
        [
            "open smtp.example.org:25 tls 1500",
            "closed",
            "open smtp.example.org:25 plain 1500",
            "closed",
            "open smtp.example.org:587 starttls 1500",
            "write AUTH value",
            "tls",
            "closed",
            "closed"
        ]
    );
}

#[wasm_bindgen_test]
async fn a_host_offering_no_streams_or_null_ones_opens_no_connection() {
    let unstreamed = |vars: &JsValue| {
        let offered = host(vars);
        js_sys::Reflect::set(&offered, &"streams".into(), &JsValue::NULL).unwrap();
        offered
    };
    for hosted in [hosted(), JsHost::new(unstreamed(&object(&[])))] {
        let opened = hosted.streams(&Outbound::default()).unwrap();
        assert_eq!(
            opened
                .dial(dial("smtp.example.org", 465, Opening::Tls))
                .await
                .err(),
            Some(HttpError::new(
                UnansweredKind::Unconnected,
                &SecretText::plain("smtp.example.org:465"),
                UNSTREAMED
            ))
        );
    }
}
