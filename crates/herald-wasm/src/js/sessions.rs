use std::future::{Future, ready};
use std::rc::Rc;
use std::time::Duration;

use herald_compose::{Composed, Left, SocketReach, Told, told, unqueried};
use herald_core::DestinationName;
use herald_flows::{Job, Place, Taker};
use js_sys::Promise;
use lunarlight_clock::Timer;
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{DynWebSocket, Guarded, Handshake, Received, WebSocket, WebSockets};
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use super::bindings::{SocketObject, SocketsObject, log, set_timeout};
use super::host::JsHost;
use super::{member, settled};
use crate::numbers::count;

/// The WebSocket connections the host opens, to what sessions may reach,
/// each writing no secret over a `ws` connection unless its handshake
/// allows cleartext. The host's sockets read messages as long as the host
/// takes, whatever a handshake's most.
pub(crate) struct JsSockets {
    pub(crate) opener: SendWrapper<SocketsObject>,
    pub(crate) reach: SocketReach,
}

/// One connection the host opened, carrying text, with where it goes, as
/// an error names it. The host's sockets have no pings to send, carry no
/// binary message and offer no close, so closing one does nothing.
pub(crate) struct JsSocket(SendWrapper<SocketObject>, SecretText);

/// Why a binary message is refused.
pub(crate) const TEXT_ALONE: &str = "this host's sockets carry text alone";

impl WebSockets for JsSockets {
    fn open(
        &self,
        handshake: Handshake,
    ) -> impl Future<Output = Result<Box<dyn DynWebSocket>, HttpError>> + Send {
        let (admitted, place) = (
            self.reach.admitted(&handshake),
            unqueried(&handshake.url.expose()),
        );
        let opener = self.opener.clone();
        SendWrapper::new(async move {
            let url = admitted?;
            let socket = settled(opener.open(url.as_str()))
                .await
                .map_err(|reason| HttpError::new(UnansweredKind::Broken, &place, reason))?;
            let socket = JsSocket(SendWrapper::new(socket.unchecked_into()), place);
            Ok(Box::new(Guarded::socket(socket, &handshake)) as Box<dyn DynWebSocket>)
        })
    }
}

impl WebSocket for JsSocket {
    fn send(&mut self, text: SecretText) -> impl Future<Output = Result<(), HttpError>> + Send {
        let (socket, place) = (self.0.clone(), self.1.clone());
        SendWrapper::new(async move {
            settled(socket.send(&text.expose()))
                .await
                .map(|_| ())
                .map_err(|reason| HttpError::new(UnansweredKind::Broken, &place, reason))
        })
    }

    fn send_binary(&mut self, _: Vec<u8>) -> impl Future<Output = Result<(), HttpError>> + Send {
        ready(Err(HttpError::new(
            UnansweredKind::Unsendable,
            &self.1,
            TEXT_ALONE,
        )))
    }

    fn receive(&mut self) -> impl Future<Output = Result<Received, HttpError>> + Send {
        let (socket, place) = (self.0.clone(), self.1.clone());
        SendWrapper::new(async move {
            let received = settled(socket.receive())
                .await
                .map_err(|reason| HttpError::new(UnansweredKind::Broken, &place, reason))?;
            Ok(member(&received, "text").as_string().map_or_else(
                || {
                    Received::Closed(
                        member(&received, "closed")
                            .as_f64()
                            .and_then(count)
                            .and_then(|code| u16::try_from(code).ok()),
                    )
                },
                Received::Text,
            ))
        })
    }

    fn ping(&mut self) -> impl Future<Output = Result<bool, HttpError>> + Send {
        ready(Ok(false))
    }

    fn close(&mut self, _: u16) -> impl Future<Output = ()> + Send {
        ready(())
    }
}

/// Waiting, with the host's `setTimeout`.
pub(crate) struct JsTimer;

impl Timer for JsTimer {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        let milliseconds =
            u32::try_from(duration.as_millis()).map_or(f64::from(u32::MAX), f64::from);
        let waited = Promise::new(&mut |resolve, _| {
            let _ = set_timeout(&resolve, milliseconds);
        });
        SendWrapper::new(async move {
            let _ = JsFuture::from(waited).await;
        })
    }
}

/// Where the sessions hand each command's work: done on the host's event
/// loop, at most so many at once.
pub(crate) struct JsTaker {
    pub(crate) composed: Rc<Composed<'static, JsHost>>,
}

impl Taker for JsTaker {
    type Place = Place;

    fn place(&self) -> Option<Place> {
        self.composed.place()
    }

    fn fill(&self, place: Place, job: Job) {
        let composed = Rc::clone(&self.composed);
        spawn_local(async move {
            let worked = told::worked(&composed.work(Left::new(job, place)).await);
            for line in composed.log().lines(worked) {
                log(&line);
            }
        });
    }

    fn report(&self, destination: &DestinationName, said: String) {
        let told = Told::info(format!("{}: {said}", destination.as_str()));
        if let Some(line) = self.composed.log().written(&told) {
            log(&line);
        }
    }
}
