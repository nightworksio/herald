use std::future::Future;

use herald_ports::{Opening, handed_out};
use js_sys::Uint8Array;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast as _;

use super::bindings::{StreamObject, StreamsObject};
use super::{bytes, settled};

/// Why a dial held to addresses is refused: the host connects to a host
/// by its name.
pub(crate) const HELD: &str = "it is held to addresses, and this host looks names up itself";

/// Why TLS does not begin where bytes are held that were not read.
pub(crate) const AHEAD: &str = "more was received than was read before TLS began";

/// The TCP connections the host opens, where it offers them (ADR-0094):
/// `cloudflare:sockets` on a Worker, `node:net` and `node:tls` on Node and
/// Bun, `Deno.connect` on Deno.
pub(crate) struct JsStreams {
    pub(crate) opener: SendWrapper<StreamsObject>,
    pub(crate) timeout: f64,
}

/// One connection the host opened, closed once dropped, with where it
/// goes, as an error names it, what a read received beyond the buffer it
/// was read into, and whether it is secured.
pub(crate) struct JsStream {
    stream: SendWrapper<StreamObject>,
    place: SecretText,
    rest: Vec<u8>,
    secured: bool,
}

/// How the host names `opening`.
const fn named(opening: Opening) -> &'static str {
    match opening {
        Opening::Tls => "tls",
        Opening::StartTls => "starttls",
        Opening::Plain => "plain",
    }
}

/// `reason`, the failure of a connection to `place`.
fn broken(place: &SecretText, reason: impl std::fmt::Display) -> HttpError {
    HttpError::new(UnansweredKind::Broken, place, reason)
}

impl Dialer for JsStreams {
    fn dial(
        &self,
        dial: Dial,
    ) -> impl Future<Output = Result<Box<dyn DynStream>, HttpError>> + Send {
        let opener = self.opener.clone();
        let timeout = self.timeout;
        SendWrapper::new(async move {
            let place = dial.place();
            if dial.addresses.is_some() {
                return Err(HttpError::new(UnansweredKind::Refused, &place, HELD));
            }
            let opening = named(Opening::of(&dial));
            let connection = settled(opener.open(dial.host(), dial.port(), opening, timeout))
                .await
                .map_err(|reason| HttpError::new(UnansweredKind::Unconnected, &place, reason))?;
            Ok(Box::new(JsStream {
                stream: SendWrapper::new(connection.unchecked_into()),
                place,
                rest: Vec::new(),
                secured: dial.opens_secured(),
            }) as Box<dyn DynStream>)
        })
    }
}

impl Stream for JsStream {
    fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = Result<usize, HttpError>> + Send {
        SendWrapper::new(async move {
            if self.rest.is_empty() && !buffer.is_empty() {
                let read = settled(self.stream.read())
                    .await
                    .map_err(|reason| broken(&self.place, reason))?;
                self.rest = bytes(&read);
            }
            Ok(handed_out(&mut self.rest, buffer))
        })
    }

    fn write(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        let (stream, place) = (self.stream.clone(), self.place.clone());
        SendWrapper::new(async move {
            let written = Uint8Array::from(text.expose().as_bytes());
            settled(stream.write(&written))
                .await
                .map(|_| ())
                .map_err(|reason| broken(&place, reason))
        })
    }

    fn start_tls(&mut self) -> impl Future<Output = Result<(), HttpError>> + Send {
        SendWrapper::new(async move {
            if !self.rest.is_empty() {
                return Err(broken(&self.place, AHEAD));
            }
            settled(self.stream.start_tls())
                .await
                .map_err(|reason| broken(&self.place, reason))?;
            self.secured = true;
            Ok(())
        })
    }

    fn secured(&self) -> bool {
        self.secured
    }

    fn close(&mut self) -> impl Future<Output = ()> + Send {
        if self.stream.valid() {
            drop(self.stream.close());
        }
        std::future::ready(())
    }
}

impl Drop for JsStream {
    fn drop(&mut self) {
        if self.stream.valid() {
            drop(self.stream.close());
        }
    }
}
