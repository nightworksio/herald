use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use herald_compose::{Composed, Left, SocketReach, Told, told};
use herald_core::DestinationName;
use herald_flows::{Job, Place, Taker};
use js_sys::{Function, Promise};
use lunarlight_clock::{Timeout, Timer};
use lunarlight_egress::{Egress, NoResolver, Outward, Policy, Unkept};
use lunarlight_egress_workers::Workers;
use lunarlight_http::HttpError;
use lunarlight_socket::{DynWebSocket, Handshake, WebSockets};
use send_wrapper::SendWrapper;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use super::bindings::{log, set_timeout};
use super::host::JsHost;

/// The WebSocket connections the Worker opens through Lunarlight's Workers
/// egress, to what sessions may reach, each opened within its silence.
pub(crate) struct JsSockets {
    reach: SocketReach,
    sockets: Egress<Workers, NoResolver>,
}

impl JsSockets {
    /// Sockets reaching only hosts under `domains`, each connection opened
    /// within `silence`, made with `connect`, `cloudflare:sockets`' own.
    ///
    /// # Errors
    ///
    /// Where Lunarlight's Workers egress cannot keep the policy.
    pub(crate) fn under<'a>(
        domains: impl IntoIterator<Item = &'a str>,
        silence: Duration,
        connect: Function,
    ) -> Result<Self, Unkept> {
        Ok(Self {
            reach: SocketReach::under(domains),
            sockets: lunarlight_egress_workers::client(socket_policy(silence), connect)?,
        })
    }
}

/// What a session's connection is held to: opened within `silence`, or
/// Lunarlight's standard where `silence` is zero, anywhere
/// [`SocketReach`] admits, as a native session's is.
pub(crate) fn socket_policy(silence: Duration) -> Policy {
    Policy {
        connect: Timeout::new(silence).unwrap_or(Policy::STANDARD.connect),
        ..Policy::STANDARD
    }
    .outward(Outward::InternalAllowed)
}

impl WebSockets for JsSockets {
    async fn open(&self, handshake: Handshake) -> Result<Box<dyn DynWebSocket>, HttpError> {
        self.reach.admitted(&handshake)?;
        self.sockets.open(handshake).await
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
    pub(crate) composed: Arc<Composed<'static, JsHost>>,
}

impl Taker for JsTaker {
    type Place = Place;

    fn place(&self) -> Option<Place> {
        self.composed.place()
    }

    fn fill(&self, place: Place, job: Job) {
        let composed = Arc::clone(&self.composed);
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
