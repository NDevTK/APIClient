//! Work, the scheduler's one currency: an instruction of the interpreter is one unit, and everything else is charged in
//! units by its input. A charge is a function of the path alone, never of what the instance had made already.

thread_local! {
    pub static LOGS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub static LOG: std::cell::RefCell<Vec<(u64, u64, &'static std::panic::Location<'static>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the driver gave a step, and what is left of it. A machine charges for a piece as it does it and rests, its
/// state complete, once nothing is left; a piece may cost more than was left, and the rest is taken from the next turn.
#[derive(Debug)]
pub struct Work {
    given: u64,
    left: i64,
    rests: bool,
}

impl Work {
    pub fn new(units: u32) -> Work {
        Work {
            given: u64::from(units),
            left: i64::from(units),
            rests: false,
        }
    }

    /// Ends the turn though nothing is charged: behind a piece of what is derived from the world's records, which is charged by the
    /// question that was asked and not by the making.
    pub fn rest(&mut self) {
        self.rests = true;
    }

    /// What is left of a turn that ended by `rest` alone, which goes on where it was: how often one rests so goes by what the instance had made
    /// already, and nothing of a path may.
    pub fn rested(&self) -> Option<u32> {
        let left = u32::try_from(self.left).ok()?;
        (self.rests && left > 0).then_some(left)
    }

    #[track_caller]
    pub fn charge(&mut self, units: u64) {
        self.left = self.left.saturating_sub_unsigned(units);
        if LOGS.get() { let at = std::panic::Location::caller(); let c = self.charged(); LOG.with(|log| log.borrow_mut().push((c, units, at))); }
    }

    /// So much of what is left, for a step that ends sooner, and then what that charged.
    pub fn part(&self, most: u32) -> Work {
        let left = self.left.max(1);
        Work::new(u32::try_from(left).unwrap_or(u32::MAX).min(most))
    }

    pub fn takes(&mut self, part: &Work) {
        self.charge(part.charged());
        self.rests |= part.rests;
    }

    /// Whether the step has to rest.
    #[inline(always)]
    pub fn is_done(&self) -> bool {
        self.left <= 0 || self.rests
    }

    #[inline(always)]
    pub fn left(&self) -> i64 {
        self.left
    }

    /// Everything charged, which the path's clock goes on by.
    pub fn charged(&self) -> u64 {
        self.given.strict_add_signed(-self.left)
    }
}

#[cfg(test)]
mod tests {
    use super::Work;

    #[test]
    fn a_rest_costs_nothing() {
        let mut work = Work::new(10);
        work.charge(3);
        work.rest();
        assert!(work.is_done());
        assert_eq!(work.charged(), 3);
    }

    #[test]
    fn a_piece_dearer_than_the_rest_is_charged_whole() {
        let mut work = Work::new(10);
        work.charge(9);
        assert!(!work.is_done());
        work.charge(100);
        assert!(work.is_done());
        assert_eq!(work.charged(), 109);
    }
}

#[track_caller]
pub fn says(units: u64) {
    if LOGS.get() { let at = std::panic::Location::caller(); LOG.with(|log| { let mut log = log.borrow_mut(); let c = log.last().map_or(0, |of| of.0); log.push((c, units, at)); }); }
}
