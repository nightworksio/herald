//! Prints the settings reference `.docs/settings.md` holds.

#[expect(clippy::print_stdout, reason = "the reference is this tool's output")]
fn main() {
    let kinds = herald_compose::kinds();
    print!(
        "{}",
        herald_config::reference(&herald_config::schema(&kinds), &kinds)
    );
}
