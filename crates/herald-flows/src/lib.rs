//! herald's commands as flows over the ports (ADR-0001): each driver
//! constructs its ports and hands them to the same flow.
//!
//! [`prepare`] resolves a config's credentials and marker keys, and
//! [`Prepared::connect`] gives each route and source the `Http` that
//! reaches it. [`announce`] then sends an event to every route that takes
//! it, once, finishing what an earlier run left (ADR-0005); [`poll`] asks
//! each source for what it has not seen and announces it (ADR-0003); and
//! [`housekeep`] does each thread's chores as they fall due. [`verified`]
//! lets an inbound request through only once its signature is its sender's
//! (ADR-0007), and [`answer`] answers every request `herald server` and the
//! serverless drivers take, leaving its work to [`work`]. [`Sessions`]
//! holds the sessions a destination carries commands over. [`doctor`]
//! names what a config asks for that cannot be served, and [`preview`]
//! renders each route's templates as its destination would show them.
//! [`peering`] reads a peer's discovery document, checked against the keys
//! trusted for it.

mod acting;
mod advised;
mod announce;
mod applying;
mod approve_bot;
mod approve_tokens;
mod approving;
mod audience;
mod based;
mod budget;
mod codeowned;
mod command_answers;
mod command_endpoints;
mod command_requests;
mod deciding;
mod doctor;
mod follows;
mod grouping;
mod halted;
mod header;
mod housekeep;
mod installations;
mod kept;
mod merging;
mod oidc;
mod orphans;
pub mod peering;
mod poll;
mod prepare;
mod pressing;
mod preview;
mod published;
mod publishing;
mod quieting;
mod readying;
mod recall;
mod recorded;
mod report;
mod reruns;
mod room;
pub mod round;
mod rules;
mod scope;
mod serving;
mod sessions;
mod standings;
mod status_link;
mod trial;
mod verification;
mod vouching;
mod withdraw;

pub use announce::{
    Announced, Outcome, Ports, Stop, Within, announce, announce_within, app_routes, unmentioned,
    unrouted_reason,
};
pub use applying::{
    Applied, Applying, Done, Planned, PlansAsked, RerunApplied, RerunPlans, SHARED_INSTALLATION,
    SigningIn, UNCHOSEN, UNFINISHED, UNKEPT, UNPLANNED, UNPLANNED_WITHHELD, UNSEPARATED,
    rerun_apply, rerun_plans,
};
pub use approve_bot::doctored as approve_bot_doctored;
pub use approve_tokens::{
    Handed, UNSHAPED as APPROVE_TOKEN_UNSHAPED, by_operator as approve_token_by_operator,
    doctored as approve_tokens_doctored, shaped as approve_token_shaped,
};
pub use approving::{Decision, decide, followers};
pub use budget::{Budget, Requests};
pub use command_answers::{Answer, completed, deferral, interact, press_deferral, replied};
pub use doctor::{
    Cadence, EGRESS_GUARDED, Egress, Federation, FeedShown, Findings, Gap, GrantShown, Here, Layer,
    MOST_SKIPPED_NAMED, Memory, OwnKey, PeerShown, Period, Pulls, PushShown, Reached, Rounds,
    RunShown, Shown, Smtp, SourceShown, Tier, Upgrade, Wake, Workflow, Wrangler, codeowners,
    cut_short, doctor, egress_guarded, federation, forge_teams, granted, handed_over, kept_tokens,
    keys, online, opened_sessions, recalls, secrets, shared, unserved, unsigned,
};
pub use follows::{FollowError, Followed, followed};
pub use halted::UNSAID_FAILURE;
pub use herald_kinds::Replying;
pub use housekeep::{Chored, Housekept, HousekeptSchedule, housekeep, housekeep_announcing};
pub use installations::{AHEAD as MINTED_AHEAD, variables_token};
pub use merging::{
    Acted, Applier, BranchSaid, COMMANDED, Cancel, Cancels, DRAFTED, FLOWN, Found, GONE, Handing,
    Judged, METHODS_UNREAD, MergeQueueRead, Next, OWN_DRAFTED, OWN_REGESTURED, OWN_UNSAID, RACED,
    RACED_OUT, RECANCELLED, REGESTURED, ROUNDED, RULES_RACED, Ruled, SERVED, Took, TookOut,
    UNCLAIMED, UNDRAWN, UNDUE, UNHANDED, UNMATCHED, UNMATCHED_OUT, UNNAMED, UNNAMED_CANCEL,
    UNREAD_AGAIN, UNREAD_CANCEL, UNRECORDED_HEAD, UNROLED, UNROLED_CANCEL, UNSAID_ROLE, UNTAKEN,
    Undo, allowed, applied, merge_apply, merge_branch, merge_queues, merge_round, merge_served,
    served,
};
pub use orphans::{Orphaned, orphans, orphans_cleared};
pub use poll::{
    Fresh, Remembered, Sweep, Swept, announce_held, held_or_announced, next_due, poll, poll_heard,
    release_due,
};
pub use prepare::{
    Asking, Connected, PrepareError, Prepared, PreparedPages, UnreadSecret, prepare,
};
pub use pressing::{PRESSLESS, Presses, press};
pub use preview::{
    Against, Conversation, DRY_ID, FOLLOWED, Previewed, Proof, Publisher, Recording, Sampling,
    Served, Sourced, Stepped, Talking, UNENVELOPED, UNREACHED, UPGRADED, Unmapped, Wire, delivered,
    enveloped, preview, preview_delivered, preview_delivered_group, preview_group, preview_samples,
    wired,
};
pub use publishing::{Publishing, publish};
pub use recorded::{Entries, Missed, Recorded, RefusalCounts, entries_kept};
pub use report::{queue, report};
pub use room::{Place, Room, Running};
pub use round::{ROUND_SECRET, Round};
pub use serving::{
    Answered, Did, HEALTH, Inbound, Interacted, Job, Member, Pressing, Reply, Route, Serving,
    Webhooks, Withheld, Worked, answer, busy, refusal, unplaced, unrouted, untaken, unworked, work,
};
pub use sessions::{Sessions, Taker};
pub use standings::stood;
pub use status_link::{kept_key, opens, replaced_key, signed_link};
pub use trial::{Tried, trial, trial_previewed};
pub use verification::{
    Addressed, Admission, Checking, Keys, Posting, Rejected, Verified, activity_verified, admitted,
    released, verified,
};
pub use withdraw::{Withdrawable, WithdrawablePost, withdraw, withdrawable};
