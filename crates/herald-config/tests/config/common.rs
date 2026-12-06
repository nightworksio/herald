//! What the config's tests share.

use herald_config::Kinds;

/// Every destination, source and store kind herald ships, in the order herald lists
/// them.
pub fn kinds() -> Kinds {
    Kinds::new()
        .destination::<herald_dest_discord::DiscordKind>()
        .destination::<herald_dest_fediverse::MastodonKind>()
        .destination::<herald_dest_matrix::MatrixKind>()
        .destination::<herald_dest_slack::SlackKind>()
        .destination::<herald_dest_teams::TeamsKind>()
        .destination::<herald_dest_email::EmailKind>()
        .destination::<herald_dest_fediverse::ActorKind>()
        .destination::<herald_dest_herald::HeraldKind>()
        .destination::<herald_dest_herald::PushKind>()
        .source::<herald_sources_forge::GitHubKind>()
        .source::<herald_sources_forge::GitLabKind>()
        .source::<herald_sources_forge::ForgejoKind>()
        .source::<herald_sources_forge::GhcrKind>()
        .source::<herald_sources_registry::PackagistKind>()
        .source::<herald_sources_registry::CratesIoKind>()
        .source::<herald_sources_registry::NpmKind>()
        .source::<herald_sources_registry::DockerHubKind>()
        .source::<herald_sources_registry::PyPiKind>()
        .source::<herald_sources_registry::OciKind>()
        .source::<herald_sources_feed::FeedKind>()
        .source::<herald_sources_herald::HeraldKind>()
        .store::<herald_store_sqlite::SqliteKind>()
        .store::<herald_store_postgres::PostgresKind>()
        .store::<herald_store_d1::D1Kind>()
        .store::<herald_store_durable_object::DurableObjectKind>()
        .store::<herald_store_deno_kv::DenoKvKind>()
        .store::<herald_store_fastly_kv::FastlyKvKind>()
        .store::<herald_store_dynamodb::DynamodbKind>()
        .store::<herald_store_git_branch::GitBranchKind>()
        .store::<herald_store_forgejo_branch::ForgejoBranchKind>()
        .store::<herald_store_gitlab_branch::GitLabBranchKind>()
        .store::<herald_store_markers::MarkersKind>()
        .store::<herald_store_actions_cache::ActionsCacheKind>()
        .store::<herald_store_repo_variables::RepoVariablesKind>()
        .hosts(&HOSTS)
}

/// The hosts herald runs on, as `herald doctor --layer` names them.
pub const HOSTS: [&str; 11] = [
    "actions",
    "worker",
    "deno",
    "lambda",
    "azure",
    "wasi",
    "spin",
    "spin-postgres",
    "fastly",
    "node",
    "server",
];
