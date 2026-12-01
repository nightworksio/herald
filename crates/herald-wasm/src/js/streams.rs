use herald_ports::{Boxed, HttpError, Opening, SecretText, Stream, Streams};
use js_sys::Uint8Array;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast as _;

use super::bindings::{StreamObject, StreamsObject};
use super::{bytes, settled};

/// The TCP connections the host opens, where it offers them (ADR-0094):
/// `cloudflare:sockets` on a Worker, `node:net` and `node:tls` on Node,
/// Bun, Vercel and Netlify, `Deno.connect` on Deno.
pub(crate) struct JsStreams {
    pub(crate) opener: SendWrapper<StreamsObject>,
    pub(crate) timeout: f64,
}

impl std::fmt::Debug for JsStreams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JsStreams")
    }
}

/// One connection the host opened, closed once dropped.
pub(crate) struct JsStream(SendWrapper<StreamObject>);

/// How the host names `opening`.
const fn named(opening: Opening) -> &'static str {
    match opening {
        Opening::Tls => "tls",
        Opening::StartTls => "starttls",
        Opening::Plain => "plain",
    }
}

/// `reason`, a connection's failure, as herald names it.
fn broken(reason: String) -> HttpError {
    HttpError::Unreachable { reason }
}

impl Streams for JsStreams {
    fn open<'a>(
        &'a self,
        host: &'a str,
        port: u16,
        opening: Opening,
    ) -> Boxed<'a, Result<Box<dyn Stream>, HttpError>> {
        let opener = self.opener.clone();
        let timeout = self.timeout;
        Box::pin(SendWrapper::new(async move {
            let connection = settled(opener.open(host, port, named(opening), timeout))
                .await
                .map_err(|reason| HttpError::Unconnected { reason })?;
            Ok(
                Box::new(JsStream(SendWrapper::new(connection.unchecked_into())))
                    as Box<dyn Stream>,
            )
        }))
    }
}

impl Stream for JsStream {
    fn write(&mut self, text: SecretText) -> Boxed<'_, Result<(), HttpError>> {
        let stream = self.0.clone();
        Box::pin(SendWrapper::new(async move {
            let written = Uint8Array::from(text.expose().as_bytes());
            settled(stream.write(&written))
                .await
                .map(|_| ())
                .map_err(broken)
        }))
    }

    fn read(&mut self) -> Boxed<'_, Result<Vec<u8>, HttpError>> {
        let stream = self.0.clone();
        Box::pin(SendWrapper::new(async move {
            let read = settled(stream.read()).await.map_err(broken)?;
            Ok(if read.is_null() || read.is_undefined() {
                Vec::new()
            } else {
                bytes(&read)
            })
        }))
    }

    fn start_tls(&mut self) -> Boxed<'_, Result<(), HttpError>> {
        let stream = self.0.clone();
        Box::pin(SendWrapper::new(async move {
            settled(stream.start_tls())
                .await
                .map(|_| ())
                .map_err(broken)
        }))
    }
}

impl Drop for JsStream {
    fn drop(&mut self) {
        if self.0.valid() {
            drop(self.0.close());
        }
    }
}
