#![allow(
    clippy::unused_async_trait_impl,
    reason = "the model answers at once, and is written as the async trait it fakes"
)]

mod actions_policy;
mod activitypub;
mod announce;
mod approve_token;
mod apps;
mod commands;
mod deployments;
mod doctor;
mod doctor_stand_ins;
mod doctoring;
mod doctoring_wrangler;
mod files;
mod first_run;
mod followers;
mod forges;
mod hooked;
mod housekeep;
mod import;
mod init;
mod init_email;
mod init_post;
mod init_trigger;
mod init_workflow;
mod keygen;
mod lambda;
mod load;
mod merge_queue;
mod milestones;
mod pages;
mod peers;
mod poll;
mod presets;
mod preview;
mod preview_destination;
mod preview_email;
mod preview_event;
mod preview_served;
mod queue;
mod release;
mod rerun;
mod runs;
mod secrets;
mod server;
mod setup;
mod setup_queue;
mod status;
mod stores;
mod teams;
mod withdraw;
mod world;
