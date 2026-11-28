use crate::message::{List, Position, Recipients};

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
        let all = || recipients.positioned().map(|(place, _)| place);
        match self {
            Self::Together => vec![Mailing::of(recipients.clone(), false, all())],
            Self::BlindNamed => vec![Mailing::of(recipients.clone(), true, all())],
            Self::Separately => recipients
                .positioned()
                .map(|(place, mailbox)| {
                    Mailing::of(
                        Recipients::alone(place.list, mailbox),
                        fields_alone && place.list == List::Bcc,
                        [place].into_iter(),
                    )
                })
                .collect(),
            Self::BlindApart if recipients.bcc().is_empty() => {
                vec![Mailing::of(recipients.clone(), false, all())]
            }
            Self::BlindApart => {
                let named = recipients.named().map(|named| {
                    let places = named.positioned().map(|(place, _)| place).collect();
                    Mailing {
                        recipients: named,
                        blind: false,
                        reaches: places,
                    }
                });
                let blind = recipients
                    .positioned()
                    .filter(|(place, _)| place.list == List::Bcc)
                    .map(|(place, mailbox)| {
                        Mailing::of(
                            Recipients::alone(List::Bcc, mailbox),
                            true,
                            [place].into_iter(),
                        )
                    });
                named.into_iter().chain(blind).collect()
            }
        }
    }
}
