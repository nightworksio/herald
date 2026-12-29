use jiff::Timestamp;
use lunarlight_clock::Clock;

/// A clock that always tells one time, for what is judged or dated at a time
/// already read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At(pub Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_at_a_time_tells_that_time() {
        let at = Timestamp::from_second(1_700_000_000).unwrap();
        assert_eq!(At(at).now(), at);
    }
}
