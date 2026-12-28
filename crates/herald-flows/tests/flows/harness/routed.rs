use herald_flows::{Answered, Inbound, Route, Serving};
use herald_ports::{Keyring, Store};
use lunarlight_clock::Clock;
use lunarlight_crypto::{Sealer, Signer, Verifier};
use lunarlight_http::percent::decode_text;
use lunarlight_http::{Http, PathTemplate};
use lunarlight_rand::Random;

/// The answer to `inbound` by the route of [`Route::ALL`] its method and
/// path find among those `serving` serves, as herald's application finds
/// it.
pub(crate) async fn answer<
    S: Store,
    C: Clock,
    G: Signer + Sealer + Random,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    let path = inbound
        .path
        .strip_prefix(serving.config.server.base.as_str())
        .expect("a path under the base");
    let path = if path.is_empty() { "/" } else { path };
    let found: Vec<(Route, Vec<String>)> = Route::ALL
        .into_iter()
        .filter(|route| route.served(serving.config, serving.served.is_some()))
        .filter_map(|route| {
            let template: PathTemplate = route.template().parse().unwrap();
            let named = template.matches(path)?;
            Some((
                route,
                named
                    .into_iter()
                    .map(|(_, value)| decode_text(value).unwrap())
                    .collect(),
            ))
        })
        .collect();
    let method = if inbound.method == "HEAD" {
        "GET"
    } else {
        inbound.method
    };
    if let Some((route, named)) = found
        .iter()
        .find(|(route, _)| route.method().as_str() == method)
    {
        let named: Vec<&str> = named.iter().map(String::as_str).collect();
        return herald_flows::answer(serving, (*route, &named), inbound).await;
    }
    if found.is_empty() {
        return herald_flows::unrouted();
    }
    let methods: Vec<&str> = found
        .iter()
        .map(|(route, _)| route.method().as_str())
        .collect();
    let mut refused = herald_flows::untaken();
    refused
        .reply
        .headers
        .push(("allow".to_owned(), methods.join(", ")));
    refused
}
