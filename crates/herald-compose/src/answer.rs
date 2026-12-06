use herald_flows::{Answered, Job, Place, Reply};

/// Work left to do, holding its place in the room until it is done.
#[derive(Debug)]
pub struct Left {
    pub(crate) job: Job,
    pub(crate) place: Place,
    pub(crate) from: Option<usize>,
}

impl Left {
    /// `job`, holding `place`, its outbound requests counted from when its
    /// work starts.
    #[must_use]
    pub fn new(job: Job, place: Place) -> Self {
        Self {
            job,
            place,
            from: None,
        }
    }
}

/// What herald answers a request on a host: the reply, the reason a refusal
/// is logged with, and the work it leaves, holding its place.
#[derive(Debug)]
pub struct Answer {
    /// The reply.
    pub reply: Reply,
    /// Why the request was refused, for the log alone (ADR-0007).
    pub refused: Option<String>,
    /// The work to do once the reply is sent.
    pub left: Option<Left>,
    /// What a round it asked for did, in words.
    pub said: Vec<crate::Told>,
    /// Whether it wakes the merge queues whose steps this host's own alarm
    /// takes, which its work then leaves out (ADR-0087).
    pub wake: bool,
}

impl Answer {
    /// It with the wakes of merge queues its work carries taken out, and
    /// `wake` holding where it carried one, for a host whose own alarm
    /// steps them.
    #[must_use]
    pub(crate) fn alarmed(mut self) -> Self {
        let Some(left) = self.left.take() else {
            return self;
        };
        let (job, woke) = left.job.unwoken();
        self.wake = woke;
        self.left = job.map(|job| Left {
            job,
            place: left.place,
            from: left.from,
        });
        self
    }
}

impl From<Answered> for Answer {
    fn from(answered: Answered) -> Self {
        Self {
            reply: answered.reply,
            refused: answered.refused,
            left: None,
            said: Vec::new(),
            wake: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use herald_core::SourceName;
    use herald_flows::{Room, Verified, refusal};

    use super::*;

    /// An answer leaving `job`, where one is given.
    fn leaving(room: &Room, job: Option<Job>) -> Answer {
        Answer {
            left: job.map(|job| Left::new(job, room.place().unwrap())),
            ..refusal(202, "accepted").into()
        }
    }

    #[test]
    fn an_alarm_takes_the_merge_steps_out_of_the_work_left_and_keeps_the_rest() {
        let room = Room::new(2);
        let scheme = herald_dest_fediverse::ACTOR_SCHEME;
        let verified = Verified::default();
        let step = Job::Step {
            source: SourceName::new("app"),
            scheme,
            verified: verified.clone(),
        };
        let poll = Job::Poll {
            source: SourceName::new("app"),
            scheme,
            verified,
            relist: false,
        };
        let nothing = leaving(&room, None).alarmed();
        assert!(!nothing.wake && nothing.left.is_none());
        let both = leaving(&room, Some(Job::Each(vec![poll.clone(), step]))).alarmed();
        assert!(both.wake);
        assert_eq!(both.left.map(|left| left.job), Some(Job::Each(vec![poll])));
    }
}
