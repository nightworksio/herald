use lunarlight_mail::{Error, Mailbox, Recipients};

use crate::message::{List, Position};

/// `mailbox` alone, in `list`: the person a route mentions stands in `to`.
///
/// # Errors
///
/// Where Lunarlight takes no such recipients.
pub(crate) fn alone(list: List, mailbox: &Mailbox) -> Result<Recipients, Error> {
    let only = || vec![mailbox.clone()];
    let (to, cc, bcc) = match list {
        List::To | List::Mentioned => (only(), Vec::new(), Vec::new()),
        List::Cc => (Vec::new(), only(), Vec::new()),
        List::Bcc => (Vec::new(), Vec::new(), only()),
    };
    Recipients::new(to, cc, bcc)
}

/// Those `recipients` writes in its `To` and `Cc` fields, where it names
/// any.
fn named(recipients: &Recipients) -> Option<Recipients> {
    Recipients::new(
        recipients.to().to_vec(),
        recipients.cc().to_vec(),
        Vec::new(),
    )
    .ok()
}

/// Each recipient of `recipients`, by its place in the route's lists.
fn places(recipients: &Recipients) -> impl Iterator<Item = (Position, &Mailbox)> {
    recipients
        .positioned()
        .map(|(place, mailbox)| (Position::from(place), mailbox))
}

/// How each step's recipients are sent its messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Copying {
    /// One message to them all, its blind copies beside it.
    #[default]
    Together,
    /// One message to each recipient, naming it alone.
    Separately,
    /// One message to `to` and `cc`, and one to each `bcc` address, naming
    /// it alone in its `Bcc` field.
    BlindApart,
    /// One message to them all, naming its blind copies in its `Bcc`
    /// field.
    BlindNamed,
}

/// One message of a step: whom it goes to, whether its blind copies stand
/// in its `Bcc` field, and each recipient's place in the route's lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailing {
    /// Whom it goes to.
    pub recipients: Recipients,
    /// Whether its `bcc` is written in a `Bcc` field.
    pub blind: bool,
    /// Each of its recipients' places in the route's lists.
    pub reaches: Vec<Position>,
}

impl Mailing {
    fn of(recipients: Recipients, blind: bool, places: impl Iterator<Item = Position>) -> Self {
        Self {
            recipients,
            blind,
            reaches: places.collect(),
        }
    }
}

impl Copying {
    /// The messages each step sends `recipients`, for a transport that
    /// reads a message's recipients from its fields alone where
    /// `fields_alone`.
    #[must_use]
    pub fn mailings(self, recipients: &Recipients, fields_alone: bool) -> Vec<Mailing> {
        let all = || places(recipients).map(|(place, _)| place);
        match self {
            Self::Together => vec![Mailing::of(recipients.clone(), false, all())],
            Self::BlindNamed => vec![Mailing::of(recipients.clone(), true, all())],
            Self::Separately => places(recipients)
                .filter_map(|(place, mailbox)| {
                    Some(Mailing::of(
                        alone(place.list, mailbox).ok()?,
                        fields_alone && place.list == List::Bcc,
                        [place].into_iter(),
                    ))
                })
                .collect(),
            Self::BlindApart => {
                let named = named(recipients).map(|named| {
                    let reaches = places(&named).map(|(place, _)| place).collect();
                    Mailing {
                        recipients: named,
                        blind: false,
                        reaches,
                    }
                });
                let blind = places(recipients)
                    .filter(|(place, _)| place.list == List::Bcc)
                    .filter_map(|(place, mailbox)| {
                        Some(Mailing::of(
                            alone(List::Bcc, mailbox).ok()?,
                            true,
                            [place].into_iter(),
                        ))
                    });
                named.into_iter().chain(blind).collect()
            }
        }
    }
}
