//! Prints the security page `.docs/security.md` holds.

#[expect(clippy::print_stdout, reason = "the page is this tool's output")]
fn main() {
    print!("{}", herald_compose::security::security());
}
