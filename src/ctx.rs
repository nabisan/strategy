use ledger::Ledger;
use time_ns::Time;
use venue::ClientOrderId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coids {
    next: u64,
}

impl Coids {
    pub const fn new(next: u64) -> Coids {
        Coids { next }
    }

    pub fn take(&mut self) -> ClientOrderId {
        let c = ClientOrderId(self.next);
        self.next += 1;
        c
    }
}

#[derive(Debug)]
pub struct Ctx<'a> {
    pub now: Time,
    pub ledger: &'a Ledger,
    pub coids: &'a mut Coids,
}

impl Ctx<'_> {
    pub fn coid(&mut self) -> ClientOrderId {
        self.coids.take()
    }
}
