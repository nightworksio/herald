//! The permissions Discord resolves for a bot in a channel: those of its
//! roles, then each overwrite.

use super::*;

const SATELLITES: &str = "1566184281406170005";
const STRANGER: &str = "1566184281406179998";
const SEND_IN_THREADS: u64 = 1 << 38;
const CREATE_THREADS: u64 = 1 << 35;

struct Resolved {
    case: &'static str,
    everyone: u64,
    roles: &'static [(&'static str, u64)],
    held: &'static [&'static str],
    overwrites: Vec<Value>,
    threaded: bool,
    lacking: &'static [&'static str],
}

fn lacking(resolved: &Resolved, owner: &str) -> Vec<String> {
    let mut roles = vec![role(GUILD, "@everyone", resolved.everyone, (0, false))];
    roles.extend(
        resolved
            .roles
            .iter()
            .map(|(id, permissions)| role(id, id, *permissions, (1, false))),
    );
    let delivery = Delivery {
        thread: resolved.threaded.then(|| Thread {
            name: "{{ tag }}".to_owned(),
            archive_after: None,
            lock_after: None,
        }),
        ..Delivery::default()
    };
    checked(
        &discord(false, None),
        (&delivery, Recorded::Kept),
        (
            json!({ "id": CHANNEL, "type": 5, "guild_id": GUILD, "permission_overwrites": resolved.overwrites }),
            json!({ "id": GUILD, "owner_id": owner, "roles": roles }),
            held(resolved.held),
        ),
    )
    .into_iter()
    .filter_map(|probe| match probe {
        Probe::Route {
            key: Some("channel"),
            why,
        } => why
            .strip_prefix("the bot lacks ")
            .and_then(|lacked| lacked.split_once(" in the channel"))
            .map(|(name, _)| name.to_owned()),
        _ => None,
    })
    .collect()
}

/// How the overwrites of `@everyone` and of the bot's roles lay over its roles.
fn by_roles() -> Vec<Resolved> {
    vec![
        Resolved {
            case: "@everyone denied Send Messages, allowed to a role the bot does not hold",
            everyone: VIEW,
            roles: &[(HERALD, SEND), (SATELLITES, 0)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(GUILD, ROLE, (0, SEND)),
                overwrite(SATELLITES, ROLE, (SEND, 0)),
            ],
            threaded: false,
            lacking: &["Send Messages"],
        },
        Resolved {
            case: "the bot holds the role allowed it, listed before @everyone",
            everyone: VIEW,
            roles: &[(HERALD, SEND), (SATELLITES, 0)],
            held: &[HERALD, SATELLITES],
            overwrites: vec![
                overwrite(SATELLITES, ROLE, (SEND, 0)),
                overwrite(GUILD, ROLE, (0, SEND)),
            ],
            threaded: false,
            lacking: &[],
        },
        Resolved {
            case: "one role's allow outweighs another's deny",
            everyone: VIEW,
            roles: &[(HERALD, 0), (SATELLITES, 0)],
            held: &[HERALD, SATELLITES],
            overwrites: vec![
                overwrite(HERALD, ROLE, (0, SEND)),
                overwrite(SATELLITES, ROLE, (SEND, 0)),
            ],
            threaded: false,
            lacking: &[],
        },
        Resolved {
            case: "a role's deny outweighs @everyone's allow",
            everyone: VIEW,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(GUILD, ROLE, (SEND, 0)),
                overwrite(HERALD, ROLE, (0, SEND)),
            ],
            threaded: false,
            lacking: &["Send Messages"],
        },
        Resolved {
            case: "@everyone's allow grants what no role holds",
            everyone: VIEW,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![overwrite(GUILD, ROLE, (SEND, 0))],
            threaded: false,
            lacking: &[],
        },
    ]
}

/// How the bot's own overwrite, Administrator and View Channel lay over the rest.
fn by_member() -> Vec<Resolved> {
    vec![
        Resolved {
            case: "the bot's own deny outweighs its role's allow",
            everyone: VIEW,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(HERALD, ROLE, (SEND, 0)),
                overwrite(BOT, MEMBER, (0, SEND)),
            ],
            threaded: false,
            lacking: &["Send Messages"],
        },
        Resolved {
            case: "the bot's own allow outweighs its role's deny",
            everyone: VIEW | SEND,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(BOT, MEMBER, (SEND, 0)),
                overwrite(HERALD, ROLE, (0, SEND)),
            ],
            threaded: false,
            lacking: &[],
        },
        Resolved {
            case: "another member's allow is not the bot's",
            everyone: VIEW | SEND,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(GUILD, ROLE, (0, SEND)),
                overwrite(STRANGER, MEMBER, (SEND, 0)),
            ],
            threaded: false,
            lacking: &["Send Messages"],
        },
        Resolved {
            case: "a role's overwrite is not the member's of the same id",
            everyone: VIEW | SEND,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![overwrite(BOT, ROLE, (0, SEND))],
            threaded: false,
            lacking: &[],
        },
        Resolved {
            case: "Administrator outweighs every overwrite",
            everyone: 0,
            roles: &[(HERALD, ADMINISTRATOR)],
            held: &[HERALD],
            overwrites: vec![
                overwrite(GUILD, ROLE, (0, VIEW | SEND)),
                overwrite(HERALD, ROLE, (0, VIEW | SEND)),
                overwrite(BOT, MEMBER, (0, VIEW | SEND)),
            ],
            threaded: true,
            lacking: &[],
        },
        Resolved {
            case: "without View Channel nothing else is left",
            everyone: VIEW | SEND,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![overwrite(HERALD, ROLE, (0, VIEW))],
            threaded: false,
            lacking: &["View Channel", "Send Messages"],
        },
    ]
}

/// How a thread's permissions come from its parent channel.
fn in_threads() -> Vec<Resolved> {
    vec![
        Resolved {
            case: "a thread takes its parent's overwrites",
            everyone: VIEW | SEND | SEND_IN_THREADS | CREATE_THREADS,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: vec![overwrite(GUILD, ROLE, (0, SEND_IN_THREADS))],
            threaded: true,
            lacking: &["Send Messages in Threads"],
        },
        Resolved {
            case: "Send Messages does not carry into a thread",
            everyone: VIEW | SEND | CREATE_THREADS,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: Vec::new(),
            threaded: true,
            lacking: &["Send Messages in Threads"],
        },
        Resolved {
            case: "Send Messages in Threads does not post in the channel",
            everyone: VIEW | SEND_IN_THREADS | CREATE_THREADS,
            roles: &[(HERALD, 0)],
            held: &[HERALD],
            overwrites: Vec::new(),
            threaded: true,
            lacking: &["Send Messages"],
        },
    ]
}

#[test]
fn the_bot_s_permissions_in_a_channel_are_its_roles_then_each_overwrite_in_discord_s_order() {
    let cases: Vec<Resolved> = [by_roles(), by_member(), in_threads()]
        .into_iter()
        .flatten()
        .collect();
    for resolved in &cases {
        assert_eq!(
            lacking(resolved, "1"),
            resolved.lacking,
            "{}",
            resolved.case
        );
    }
    let owned = Resolved {
        case: "the server's owner",
        everyone: 0,
        roles: &[],
        held: &[],
        overwrites: vec![overwrite(GUILD, ROLE, (0, VIEW | SEND))],
        threaded: true,
        lacking: &[],
    };
    assert_eq!(lacking(&owned, BOT), owned.lacking, "{}", owned.case);
}
