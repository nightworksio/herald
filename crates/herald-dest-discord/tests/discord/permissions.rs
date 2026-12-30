//! What doctor `--online` says of the permissions a Discord bot holds in
//! its route's channel, against what the route's delivery needs
//! (ADR-0002, ADR-0004).

use herald_core::{ActLine, Acting, Delivery, Edits, Mentions, Pinning, RoleId, Thread};
use herald_dest_discord::{Credential, Discord, RouteOptions, Subscribe};
use herald_kinds::{Probe, Probing, Reach, Recorded};
use herald_testing::ScriptedHttp;
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

const BOT: &str = "1566184281406179999";
const CHANNEL: &str = "1566184281406177531";
const GUILD: &str = "1566184281406170000";
const HERALD: &str = "1566184281406170001";
const NEWS: &str = "1566184281406170002";
const QUIET: &str = "1566184281406170003";
const OTHER: &str = "1566184281406170004";
const VIEW: u64 = 1 << 10;
const SEND: u64 = 1 << 11;
const READ_HISTORY: u64 = 1 << 16;
const MENTION_EVERYONE: u64 = 1 << 17;
const MANAGE_ROLES: u64 = 1 << 28;
const ADMINISTRATOR: u64 = 1 << 3;
const ROLE: u8 = 0;
const MEMBER: u8 = 1;
const FORUM: u8 = 15;
const THREAD: u8 = 11;

fn discord(forum: bool, subscribe: Option<&str>) -> Discord {
    Discord::new(
        Credential::Bot(Secret::named("HERALD_DISCORD_TOKEN", "test-token")),
        RouteOptions {
            channel: Some(CHANNEL.to_owned()),
            forum,
            subscribe: subscribe.map(|role| Subscribe {
                role: role.to_owned(),
                button: true,
            }),
            viewers: vec![HERALD.to_owned()],
        },
        None,
    )
}

fn answer(status: u16, body: &Value) -> Response {
    Response::new(status, Headers::new(), body.to_string().into_bytes())
}

fn overwrite(id: &str, kind: u8, (allow, deny): (u64, u64)) -> Value {
    json!({ "id": id, "type": kind, "allow": allow.to_string(), "deny": deny.to_string() })
}

fn channel(kind: u8, overwrites: &[Value]) -> Value {
    let mut listed = vec![overwrite(GUILD, ROLE, (0, VIEW))];
    listed.extend_from_slice(overwrites);
    json!({ "id": CHANNEL, "type": kind, "guild_id": GUILD, "permission_overwrites": listed })
}

fn role(id: &str, name: &str, permissions: u64, (position, mentionable): (i64, bool)) -> Value {
    json!({ "id": id, "name": name, "permissions": permissions.to_string(),
        "position": position, "mentionable": mentionable })
}

fn server(owner: &str, roles: &[Value]) -> Value {
    let mut listed = vec![role(GUILD, "@everyone", VIEW | SEND, (0, false))];
    listed.extend_from_slice(roles);
    json!({ "id": GUILD, "owner_id": owner, "roles": listed })
}

fn roles() -> Vec<Value> {
    vec![
        role(HERALD, "Herald", 0, (2, false)),
        role(NEWS, "News", 0, (1, true)),
        role(QUIET, "Quiet", 0, (5, false)),
    ]
}

fn held(roles: &[&str]) -> Value {
    json!({ "roles": roles })
}

fn onboarding() -> Value {
    json!({ "default_channel_ids": [], "prompts": [] })
}

fn probed(
    discord: &Discord,
    (delivery, recorded): (&Delivery, Recorded),
    answers: Vec<Response>,
) -> (Vec<Probe>, Vec<String>) {
    let mut scripted = vec![answer(200, &json!({ "id": BOT }))];
    scripted.extend(answers);
    let http = ScriptedHttp::new(scripted);
    let probes = pollster::block_on(discord.probe(
        &http,
        delivery,
        Probing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            recorded,
            now: Timestamp::UNIX_EPOCH,
            clock: &herald_testing::FakeClock::at(Timestamp::UNIX_EPOCH),
            timer: None,
        },
    ));
    let asked = http.asked().into_iter().map(|(url, _)| url).collect();
    (probes, asked)
}

fn checked(
    discord: &Discord,
    needs: (&Delivery, Recorded),
    (channel, server, member): (Value, Value, Value),
) -> Vec<Probe> {
    let answers = vec![
        answer(200, &channel),
        answer(200, &server),
        answer(200, &member),
        answer(200, &onboarding()),
    ];
    let (mut probes, _) = probed(discord, needs, answers);
    assert_eq!(probes.first(), Some(&Probe::Taken));
    probes.remove(0);
    probes
}

fn lacks(name: &str, uses: &str) -> Probe {
    Probe::Route {
        key: Some("channel"),
        why: format!(
            "the bot lacks {name} in the channel, so herald cannot {uses}; give the bot's role {name} there"
        ),
    }
}

fn unmentionable() -> Probe {
    Probe::Route {
        key: Some("mentions"),
        why: format!(
            "the role Quiet ({QUIET}) is not mentionable and the bot lacks Mention @everyone, @here, and All Roles in the channel, so herald cannot ping it; make the role mentionable, or give the bot's role that permission there"
        ),
    }
}

fn unmanaging() -> Probe {
    Probe::Route {
        key: Some("subscribe"),
        why: "the bot lacks Manage Roles in the server, so herald cannot give or take the opt-in role as members subscribe and unsubscribe; give the bot's role Manage Roles".to_owned(),
    }
}

fn everything() -> Delivery {
    Delivery {
        thread: Some(Thread {
            name: "{{ tag }}".to_owned(),
            archive_after: Some(SignedDuration::from_hours(24)),
            lock_after: Some(SignedDuration::from_hours(48)),
        }),
        crosspost: true,
        pin: Some(Pinning::Markers),
        mentions: Mentions {
            roles: vec![RoleId::new(NEWS), RoleId::new(QUIET), RoleId::new(OTHER)],
            subscribers: false,
            people: None,
        },
        edits: Edits::Release,
        ..Delivery::default()
    }
}

#[test]
fn doctor_names_each_permission_a_route_needs_that_the_bot_lacks_and_what_herald_cannot_do_without_it()
 {
    let probes = checked(
        &discord(false, Some(QUIET)),
        (&everything(), Recorded::Posts),
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &roles()),
            held(&[HERALD]),
        ),
    );
    assert_eq!(
        probes,
        [
            lacks(
                "Send Messages in Threads",
                "post the further parts of a long announcement in its thread"
            ),
            lacks(
                "Create Public Threads",
                "open a thread from each announcement"
            ),
            lacks(
                "Manage Threads",
                "lock the threads it opened or change an announcement's thread or the parts posted in it once the thread is locked"
            ),
            lacks(
                "Pin Messages",
                "pin each announcement and unpin the route's earlier one"
            ),
            lacks(
                "Read Message History",
                "find the route's earlier pin by its marker or read its posts back for the markers the store finds its records in"
            ),
            unmentionable(),
            Probe::Route {
                key: Some("mentions"),
                why: format!(
                    "the server has no role {OTHER}, so herald cannot ping it; mention a role of the channel's server"
                ),
            },
            unmanaging(),
            Probe::Route {
                key: Some("subscribe"),
                why: format!(
                    "the opt-in role Quiet ({QUIET}) is not below the bot's highest role, so herald cannot give or take it; move the bot's role above it in the server's roles"
                ),
            },
        ]
    );
}

fn acting(line: ActLine) -> Delivery {
    Delivery {
        act: Some(Acting {
            acts: Vec::new(),
            lasts: SignedDuration::from_hours(1),
            confirm: herald_core::Confirm::default(),
            snooze: Vec::new(),
            says_login: false,
            line,
        }),
        ..Delivery::default()
    }
}

#[test]
fn an_action_s_line_needs_what_telling_it_in_a_thread_or_as_a_reply_needs() {
    let probes = |line: ActLine| {
        checked(
            &discord(false, None),
            (&acting(line), Recorded::Kept),
            (
                channel(0, &[overwrite(HERALD, ROLE, (VIEW | SEND, 0))]),
                server("1", &roles()),
                held(&[HERALD]),
            ),
        )
    };
    assert_eq!(
        probes(ActLine::Thread),
        [
            lacks(
                "Send Messages in Threads",
                "tell an action's line in the announcement's thread"
            ),
            lacks(
                "Create Public Threads",
                "open the announcement's thread for an action's line"
            ),
        ]
    );
    assert_eq!(
        probes(ActLine::Reply),
        [lacks(
            "Read Message History",
            "reply to an announcement with an action's line"
        )]
    );
    assert_eq!(probes(ActLine::Channel), []);
    let forum = checked(
        &discord(true, None),
        (&acting(ActLine::Thread), Recorded::Kept),
        (
            channel(FORUM, &[overwrite(HERALD, ROLE, (VIEW | SEND, 0))]),
            server("1", &roles()),
            held(&[HERALD]),
        ),
    );
    assert!(!format!("{forum:?}").contains("action's line"), "{forum:?}");
}

#[test]
fn a_route_that_only_posts_needs_only_to_see_and_post_in_the_channel() {
    let plain = (&Delivery::default(), Recorded::Kept);
    let granted = checked(
        &discord(false, None),
        plain,
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &roles()),
            held(&[HERALD]),
        ),
    );
    assert_eq!(granted, []);
    let unseen = checked(
        &discord(false, None),
        plain,
        (channel(0, &[]), server("1", &roles()), held(&[HERALD])),
    );
    assert_eq!(
        unseen,
        [
            lacks("View Channel", "see the channel"),
            lacks("Send Messages", "post each announcement"),
        ]
    );
}

#[test]
fn overwrites_lay_over_the_server_s_permissions_as_discord_lays_them() {
    let plain = (&Delivery::default(), Recorded::Kept);
    let probe = |overwrites: &[Value]| {
        checked(
            &discord(false, None),
            plain,
            (
                channel(0, overwrites),
                server("1", &roles()),
                held(&[HERALD, NEWS]),
            ),
        )
    };
    let allowed_over_denied = probe(&[
        overwrite(HERALD, ROLE, (VIEW, SEND)),
        overwrite(NEWS, ROLE, (SEND, 0)),
    ]);
    assert_eq!(allowed_over_denied, []);
    let allowed_again = probe(&[overwrite(HERALD, ROLE, (VIEW | SEND, 0))]);
    assert_eq!(allowed_again, []);
    let own_denial = probe(&[
        overwrite(HERALD, ROLE, (VIEW, 0)),
        overwrite(BOT, MEMBER, (0, SEND)),
    ]);
    assert_eq!(
        own_denial,
        [lacks("Send Messages", "post each announcement")]
    );
    let own_grant = probe(&[overwrite(BOT, MEMBER, (VIEW, 0))]);
    assert_eq!(
        own_grant,
        [Probe::Public(format!(
            "the member {BOT} may view the channel and the route's viewers does not list them"
        ))]
    );
}

#[test]
fn a_role_is_pinged_where_the_bot_may_mention_every_role_and_send_there() {
    let mentioning = Delivery {
        mentions: Mentions {
            roles: vec![RoleId::new(QUIET)],
            subscribers: false,
            people: None,
        },
        ..Delivery::default()
    };
    let probe = |allow: u64, deny: u64| {
        checked(
            &discord(false, None),
            (&mentioning, Recorded::Kept),
            (
                channel(0, &[overwrite(HERALD, ROLE, (allow, deny))]),
                server("1", &roles()),
                held(&[HERALD]),
            ),
        )
    };
    assert_eq!(probe(VIEW | MENTION_EVERYONE, 0), []);
    let silenced = probe(VIEW | MENTION_EVERYONE, SEND);
    assert_eq!(silenced.len(), 2);
    assert_eq!(
        silenced.first(),
        Some(&lacks("Send Messages", "post each announcement"))
    );
}

#[test]
fn a_forum_needs_what_its_posts_need_and_reads_no_posts_back() {
    let pinned = Delivery {
        pin: Some(Pinning::Store),
        ..Delivery::default()
    };
    let probes = checked(
        &discord(true, None),
        (&pinned, Recorded::Posts),
        (
            channel(FORUM, &[overwrite(HERALD, ROLE, (VIEW, SEND))]),
            server("1", &roles()),
            held(&[HERALD]),
        ),
    );
    assert_eq!(
        probes,
        [
            lacks("Send Messages", "open a post for each announcement"),
            lacks(
                "Send Messages in Threads",
                "post the further parts of a long announcement in its thread"
            ),
            lacks("Manage Threads", "pin each announcement's post"),
        ]
    );
}

#[test]
fn the_server_s_owner_and_an_administrator_lack_nothing() {
    let needs = (&everything(), Recorded::Posts);
    let owned = checked(
        &discord(false, Some(NEWS)),
        needs,
        (channel(0, &[]), server(BOT, &roles()), held(&[])),
    );
    assert_eq!(
        owned,
        [Probe::Route {
            key: Some("mentions"),
            why: format!(
                "the server has no role {OTHER}, so herald cannot ping it; mention a role of the channel's server"
            ),
        }]
    );
    let mut ruling = roles();
    ruling.push(role(OTHER, "Admin", ADMINISTRATOR, (9, true)));
    let administered = checked(
        &discord(false, Some(NEWS)),
        needs,
        (channel(0, &[]), server("1", &ruling), held(&[OTHER])),
    );
    assert_eq!(
        administered,
        [Probe::Public(format!(
            "the role Admin ({OTHER}) may view the channel and the route's viewers does not list them"
        ))]
    );
}

#[test]
fn a_bot_that_manages_roles_below_its_own_gives_the_opt_in_role() {
    let mut managing = roles();
    managing.push(role(
        OTHER,
        "Manager",
        MANAGE_ROLES | READ_HISTORY,
        (3, false),
    ));
    let probes = checked(
        &discord(false, Some(NEWS)),
        (&Delivery::default(), Recorded::Kept),
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &managing),
            held(&[HERALD, OTHER]),
        ),
    );
    assert_eq!(probes, []);
    let unheld = checked(
        &discord(false, Some(NEWS)),
        (&Delivery::default(), Recorded::Kept),
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &managing),
            held(&[HERALD]),
        ),
    );
    assert_eq!(unheld, [unmanaging()]);
    let level = checked(
        &discord(false, Some(OTHER)),
        (&Delivery::default(), Recorded::Kept),
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &managing),
            held(&[HERALD, OTHER]),
        ),
    );
    assert_eq!(
        level,
        [Probe::Route {
            key: Some("subscribe"),
            why: format!(
                "the opt-in role Manager ({OTHER}) is not below the bot's highest role, so herald cannot give or take it; move the bot's role above it in the server's roles"
            ),
        }]
    );
    let missing = checked(
        &discord(false, Some(OTHER)),
        (&Delivery::default(), Recorded::Kept),
        (
            channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))]),
            server("1", &roles()),
            held(&[]),
        ),
    );
    assert_eq!(
        missing.last(),
        Some(&Probe::Route {
            key: Some("subscribe"),
            why: format!(
                "the server has no role {OTHER}, so no member can subscribe to it; name a role of the channel's server"
            ),
        })
    );
}

fn unchecked(why: &str) -> Probe {
    Probe::Said(format!(
        "herald does not check the bot's permissions in the channel: {why}"
    ))
}

#[test]
fn doctor_says_where_it_could_not_read_what_the_bot_may_do() {
    let plain = (&Delivery::default(), Recorded::Kept);
    let refused = probed(
        &discord(false, None),
        plain,
        vec![
            answer(200, &channel(0, &[])),
            answer(200, &server("1", &roles())),
            answer(403, &json!({ "code": 50001 })),
        ],
    )
    .0;
    assert_eq!(
        refused.get(1),
        Some(&unchecked(
            "Discord would not say which roles the bot holds, as it answered 403"
        ))
    );
    let unanswered = probed(
        &discord(false, None),
        plain,
        vec![
            answer(200, &channel(0, &[])),
            answer(200, &server("1", &roles())),
        ],
    )
    .0;
    assert!(matches!(
        unanswered.get(1),
        Some(Probe::Said(said)) if said.starts_with("herald does not check the bot's permissions in the channel: Discord could not be asked which roles the bot holds: ")
    ));
    let odd_member = checked(
        &discord(false, None),
        plain,
        (
            channel(0, &[]),
            server("1", &roles()),
            json!({ "roles": "x" }),
        ),
    );
    assert_eq!(
        odd_member,
        [unchecked(
            "Discord's answer did not say which roles the bot holds"
        )]
    );
    let odd_role = checked(
        &discord(false, None),
        plain,
        (
            channel(0, &[]),
            server("1", &[role(HERALD, "Herald", 0, (1, false))])
                .to_string()
                .replace("\"0\"", "\"x\"")
                .parse()
                .unwrap(),
            held(&[HERALD]),
        ),
    );
    assert_eq!(
        odd_role.first(),
        Some(&unchecked(
            "Discord's answers did not say what the bot may do there"
        ))
    );
    let odd_overwrite = checked(
        &discord(false, None),
        plain,
        (
            channel(
                0,
                &[json!({ "id": HERALD, "type": ROLE, "allow": "x", "deny": "0" })],
            ),
            server("1", &roles()),
            held(&[HERALD]),
        ),
    );
    assert_eq!(
        odd_overwrite.first(),
        Some(&unchecked(
            "Discord's answers did not say what the bot may do there"
        ))
    );
}

fn timed_out(until: &str) -> Probe {
    Probe::Route {
        key: Some("channel"),
        why: format!(
            "the bot is timed out in the channel's server until {until}, so herald can only view the channel and read its history until then; end the bot's time-out in the server"
        ),
    }
}

#[test]
fn a_bot_timed_out_is_told_of_its_time_out_once_beside_what_its_roles_do_not_give() {
    let delivery = Delivery {
        mentions: Mentions {
            roles: vec![RoleId::new(QUIET)],
            ..Mentions::default()
        },
        ..Delivery::default()
    };
    let probes = |granted: (u64, u64), owner: &str, until: &str| {
        checked(
            &discord(false, None),
            (&delivery, Recorded::Kept),
            (
                channel(0, &[overwrite(HERALD, ROLE, granted)]),
                server(owner, &roles()),
                json!({ "roles": [HERALD], "communication_disabled_until": until }),
            ),
        )
    };
    let every = (VIEW | SEND | MENTION_EVERYONE, 0);
    let over = "1970-01-01T00:00:00Z";
    let ahead = "1970-01-01T00:00:01Z";
    assert_eq!(probes(every, "1", over), []);
    assert_eq!(probes(every, "1", ahead), [timed_out(ahead)]);
    assert_eq!(
        probes((VIEW | MENTION_EVERYONE, SEND), "1", ahead),
        [
            timed_out(ahead),
            lacks("Send Messages", "post each announcement"),
            unmentionable()
        ]
    );
    assert_eq!(probes((0, SEND), BOT, ahead), []);
}

#[test]
fn doctor_does_not_check_a_thread_nor_a_bot_discord_does_not_name() {
    let plain = (&Delivery::default(), Recorded::Kept);
    let (threaded, asked) = probed(
        &discord(false, None),
        plain,
        vec![answer(200, &channel(THREAD, &[]))],
    );
    let why = "the route's channel is a thread, whose audience herald does not read; route to its parent channel";
    assert_eq!(
        threaded,
        [
            Probe::Taken,
            unchecked(why),
            Probe::Said(format!(
                "herald withholds advisories sections from this channel: {why}"
            )),
        ]
    );
    assert_eq!(asked.len(), 2);
    let http = ScriptedHttp::new(vec![
        answer(200, &json!({ "name": "herald" })),
        answer(200, &channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))])),
        answer(200, &server("1", &roles())),
        answer(200, &onboarding()),
    ]);
    let unnamed = pollster::block_on(discord(false, None).probe(
        &http,
        plain.0,
        Probing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            recorded: plain.1,
            now: Timestamp::UNIX_EPOCH,
            clock: &herald_testing::FakeClock::at(Timestamp::UNIX_EPOCH),
            timer: None,
        },
    ));
    assert_eq!(
        unnamed,
        [
            Probe::Taken,
            unchecked("Discord did not say who the bot is")
        ]
    );
    let http = ScriptedHttp::new(vec![
        answer(200, &json!({ "id": ".." })),
        answer(200, &channel(0, &[overwrite(HERALD, ROLE, (VIEW, 0))])),
        answer(200, &server("1", &roles())),
        answer(200, &onboarding()),
    ]);
    let dotted = pollster::block_on(discord(false, None).probe(
        &http,
        plain.0,
        Probing {
            streams: &herald_ports::Unstreamed,
            signer: &herald_testing::FakeSigner,
            recorded: plain.1,
            now: Timestamp::UNIX_EPOCH,
            clock: &herald_testing::FakeClock::at(Timestamp::UNIX_EPOCH),
            timer: None,
        },
    ));
    assert!(matches!(dotted.get(1), Some(Probe::Said(_))));
    assert_eq!(dotted.len(), 2);
}

#[test]
fn a_channel_discord_does_not_describe_is_not_checked() {
    let (probes, _) = probed(
        &discord(false, None),
        (&Delivery::default(), Recorded::Kept),
        vec![answer(200, &json!({ "type": "text" }))],
    );
    assert_eq!(
        probes,
        [
            Probe::Taken,
            Probe::Said("herald withholds advisories sections from this channel: Discord's answer did not say who may view the channel".to_owned()),
        ]
    );
}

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
