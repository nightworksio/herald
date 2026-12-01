//! What doctor finds of each source approving as herald's bot: the user
//! GitLab names for the bot's token, or why the token does not work
//! (ADR-0111).

/// A note naming the bot GitLab names for each source of `serving`'s config
/// that approves as herald with a bot token, or a mistake where its token
/// could not be read or GitLab refused it.
pub async fn doctored<S, C, G, V, H, P, K>(
    serving: &crate::Serving<'_, S, C, G, V, H, P, K>,
) -> crate::Findings
where
    H: herald_ports::Http,
{
    let mut findings = crate::Findings::default();
    let Some(pressing) = serving.pressing else {
        return findings;
    };
    for (prepared, api) in &serving.connected.sources {
        let Some((approver, secret)) = serving
            .config
            .sources
            .get(&prepared.name)
            .and_then(|source| source.bot_approver(prepared.read.clone()))
            .and_then(|approver| {
                let secret = approver.approving().token.clone()?;
                Some((approver, secret))
            })
        else {
            continue;
        };
        let said = |what: &str| {
            format!(
                "herald's bot on the source {}: {what}",
                prepared.name.as_str()
            )
        };
        let user = match pressing.secrets.secret_boxed(&secret.secret).await {
            Ok(token) => approver
                .user(api, &token)
                .await
                .map_err(herald_kinds::Unpolled::into_reason),
            Err(error) => Err(format!("its token could not be read: {error}")),
        };
        match user {
            Ok((_, bot)) => findings.notes.push(said(&format!(
                "GitLab names its token's user {bot}; its role on each project is read right before each approval"
            ))),
            Err(why) => findings.mistakes.push(said(&why)),
        }
    }
    findings
}
