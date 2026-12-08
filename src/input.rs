use venue::{ClientOrderId, Event, Open, Text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimerId(pub u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub open: Vec<Open>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Submit,
    Amend,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    Start(&'a Start),
    Venue(&'a Event),
    Timer(TimerId),
    Refused {
        coid: ClientOrderId,
        what: Asked,
        reason: Text,
    },
    Halted {
        reason: Text,
    },
    Reset,
}
