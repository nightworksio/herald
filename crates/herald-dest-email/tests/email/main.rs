//! The email message as written: the addresses herald takes, every field and
//! part read back by a strict reader, the encodings at their limits, and
//! every attack on a field through the text an announcement carries; the
//! destination's table and routes as the config reads them, and each message
//! sent through Amazon SES, Mailgun, Gmail and Microsoft Graph, alone or
//! as several messages, or as its parts through Postmark and Resend.

#[cfg(test)]
mod address;
#[cfg(test)]
mod common;
#[cfg(test)]
mod config;
#[cfg(test)]
mod copies;
#[cfg(test)]
mod fits;
#[cfg(test)]
mod gmail;
#[cfg(test)]
mod graph;
#[cfg(test)]
mod injection;
#[cfg(test)]
mod judge;
#[cfg(test)]
mod mailgun;
#[cfg(test)]
mod message;
#[cfg(test)]
mod parted;
#[cfg(test)]
mod parted_config;
#[cfg(test)]
mod property;
#[cfg(test)]
mod read;
#[cfg(test)]
mod ses;
#[cfg(test)]
mod signed_in;
#[cfg(test)]
mod smtp;
#[cfg(test)]
mod smtp_config;
#[cfg(test)]
mod smtp_paths;
#[cfg(test)]
mod smtp_timed;
#[cfg(test)]
mod unwritten;
#[cfg(test)]
mod waits;
