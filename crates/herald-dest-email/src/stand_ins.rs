//! The keys of an email destination and of a route to one whose provider
//! issues their value, each with the value its placeholder stands in as
//! (ADR-0006).

use herald_kinds::{StandIn, address, domain};

/// The keys of an email destination's table.
pub(crate) const DESTINATION: &[StandIn] = &[
    StandIn {
        key: "from",
        value: address,
    },
    StandIn {
        key: "reply_to",
        value: address,
    },
    StandIn {
        key: "service_account",
        value: address,
    },
    StandIn {
        key: "user",
        value: address,
    },
    StandIn {
        key: "tenant",
        value: domain,
    },
];

/// The keys of a route to an email destination.
pub(crate) const ROUTE: &[StandIn] = &[
    StandIn {
        key: "to",
        value: address,
    },
    StandIn {
        key: "cc",
        value: address,
    },
    StandIn {
        key: "bcc",
        value: address,
    },
];

#[cfg(test)]
mod tests {
    use lunarlight_mail::{Address, Mailbox};

    use super::*;
    use crate::address::host_name;

    #[test]
    fn each_stand_in_is_an_address_or_a_domain_as_herald_writes_one() {
        for n in [0, 41, 99_999] {
            for stand_in in DESTINATION.iter().chain(ROUTE) {
                let value = (stand_in.value)(n);
                if stand_in.key == "tenant" {
                    assert!(host_name(&value), "{value}");
                } else {
                    assert!(Address::parse(&value).is_ok(), "{value}");
                    assert!(Mailbox::parse_utf8(&value).is_ok(), "{value}");
                }
            }
        }
    }
}
