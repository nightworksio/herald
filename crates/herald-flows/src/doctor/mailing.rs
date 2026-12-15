//! What a layer says of the destinations that send email by SMTP
//! (ADR-0094).

use herald_config::Config;
use herald_ports::Opening;

use super::{Findings, Layer, Smtp, Upgrade, gap};

/// The transports that send email on every layer, over `Http` alone.
const EVERYWHERE: &str = "ses, mailgun, gmail, graph, postmark or resend";

/// Each destination of `config` that sends by SMTP, as `layer` serves it:
/// a gap where it opens no connection or blocks the destination's port,
/// a note where its provider documents no port rule, and a note where the
/// destination upgrades in place and what the layer does with bytes sent
/// before the upgrade is not known.
pub(super) fn mailed(config: &Config, layer: &Layer, findings: &mut Findings) {
    for (name, destination) in &config.destinations {
        let Some(dial) = destination.streams_to() else {
            continue;
        };
        let name = name.as_str();
        let port = dial.port();
        match layer.smtp {
            Smtp::Unoffered => {
                findings.gaps.push(gap(
                    "sending email by SMTP",
                    format!("destinations.{name}.transport"),
                    format!(
                        "the {} layer opens no TCP connection; send through {EVERYWHERE}, which every layer offers",
                        layer.name
                    ),
                ));
                continue;
            }
            Smtp::Blocks { ports, source } if ports.contains(&port) => findings.gaps.push(gap(
                "sending email by SMTP",
                format!("destinations.{name}.port"),
                format!(
                    "the {} layer blocks port {port} ({source}); send to the server's submission port, 465 or 587",
                    layer.name
                ),
            )),
            Smtp::Open | Smtp::Blocks { .. } => {}
            Smtp::Undocumented => findings.notes.push(format!(
                "The destination {name} sends by SMTP to port {port}, and the provider of the {} layer documents no port rule, so whether it reaches that port is known only once it sends; herald doctor --online connects to it.",
                layer.name
            )),
        }
        if let (Opening::StartTls, Upgrade::Unknown(why)) = (Opening::of(&dial), layer.upgrade) {
            findings.notes.push(format!(
                "The destination {name} sends by SMTP over a connection upgraded to TLS in place (tls = \"starttls\") on the {} layer, where {why}; tls = \"implicit\" (port 465), TLS from the first byte, leaves nothing to upgrade and is the one to use there where the server takes it.",
                layer.name
            ));
        }
    }
}
