use std::collections::BTreeMap;

use venue::{
    ClientOrderId, Command, Event, Fill, InstrumentId, Order, OrderEvent, OrderKind, Px, Qty,
    Reject, Side, Text, Tif, VenueOrderId,
};

use crate::action::Action;
use crate::ctx::Ctx;
use crate::input::{Asked, Input, Start};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Sent,
    Working,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Sent,
    Working,
    Amending {
        px: Option<Px>,
        qty: Option<Qty>,
        back: Back,
    },
    Canceling {
        back: Back,
    },
    Unknown,
}

impl Back {
    const fn state(self) -> State {
        match self {
            Back::Sent => State::Sent,
            Back::Working => State::Working,
            Back::Unknown => State::Unknown,
        }
    }
}

impl State {
    const fn accepted(self) -> State {
        match self {
            State::Sent | State::Unknown | State::Working => State::Working,
            State::Amending { px, qty, .. } => State::Amending {
                px,
                qty,
                back: Back::Working,
            },
            State::Canceling { .. } => State::Canceling {
                back: Back::Working,
            },
        }
    }

    const fn back(self) -> Option<Back> {
        match self {
            State::Sent => Some(Back::Sent),
            State::Working | State::Amending { .. } => Some(Back::Working),
            State::Unknown => Some(Back::Unknown),
            State::Canceling { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mine {
    pub instrument: InstrumentId,
    pub side: Side,
    pub kind: OrderKind,
    pub qty: Qty,
    pub filled: Qty,
    pub voi: Option<VenueOrderId>,
    pub state: State,
}

impl Mine {
    pub fn leaves(&self) -> Qty {
        self.qty - self.filled
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub instrument: InstrumentId,
    pub side: Side,
    pub qty: Qty,
    pub kind: OrderKind,
    pub tif: Tif,
    pub post_only: bool,
    pub reduce_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Missing,
    In(State),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Filled,
    Canceled,
    Expired,
    Rejected(Reject),
    Refused(Text),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub coid: ClientOrderId,
    pub mine: Mine,
    pub from: State,
    pub fill: Option<Fill>,
    pub end: Option<End>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own {
    orders: BTreeMap<ClientOrderId, Mine>,
}

impl Own {
    pub fn new() -> Own {
        Own::default()
    }

    pub fn submit(&mut self, ctx: &mut Ctx<'_>, ask: Ask, out: &mut Vec<Action>) -> ClientOrderId {
        let coid = ctx.coid();
        self.orders.insert(
            coid,
            Mine {
                instrument: ask.instrument,
                side: ask.side,
                kind: ask.kind,
                qty: ask.qty,
                filled: Qty::default(),
                voi: None,
                state: State::Sent,
            },
        );
        out.push(Action::Command(Command::Submit(Order {
            coid,
            instrument: ask.instrument,
            side: ask.side,
            qty: ask.qty,
            kind: ask.kind,
            tif: ask.tif,
            post_only: ask.post_only,
            reduce_only: ask.reduce_only,
        })));
        coid
    }

    pub fn amend(
        &mut self,
        coid: ClientOrderId,
        px: Option<Px>,
        qty: Option<Qty>,
        out: &mut Vec<Action>,
    ) -> Result<(), Busy> {
        let m = self.orders.get_mut(&coid).ok_or(Busy::Missing)?;
        if m.state != State::Working {
            return Err(Busy::In(m.state));
        }
        m.state = State::Amending {
            px,
            qty,
            back: Back::Working,
        };
        out.push(Action::Command(Command::Amend { coid, px, qty }));
        Ok(())
    }

    pub fn cancel(&mut self, coid: ClientOrderId, out: &mut Vec<Action>) -> Result<(), Busy> {
        let m = self.orders.get_mut(&coid).ok_or(Busy::Missing)?;
        let back = m.state.back().ok_or(Busy::In(m.state))?;
        m.state = State::Canceling { back };
        out.push(Action::Command(Command::Cancel { coid }));
        Ok(())
    }

    pub fn cancel_all(&mut self, instrument: Option<InstrumentId>, out: &mut Vec<Action>) {
        for (&coid, m) in &mut self.orders {
            if instrument.is_some_and(|i| i != m.instrument) {
                continue;
            }
            let Some(back) = m.state.back() else {
                continue;
            };
            m.state = State::Canceling { back };
            out.push(Action::Command(Command::Cancel { coid }));
        }
    }

    pub fn adopt(&mut self, start: &Start) {
        for o in &start.open {
            let Some(coid) = o.coid else {
                continue;
            };
            self.orders.entry(coid).or_insert(Mine {
                instrument: o.instrument,
                side: o.side,
                kind: o.kind,
                qty: o.qty,
                filled: o.filled,
                voi: Some(o.voi),
                state: State::Working,
            });
        }
    }

    pub fn get(&self, coid: ClientOrderId) -> Option<&Mine> {
        self.orders.get(&coid)
    }

    pub fn open(&self) -> impl Iterator<Item = (ClientOrderId, &Mine)> {
        self.orders.iter().map(|(c, m)| (*c, m))
    }

    pub fn on(&self, instrument: InstrumentId) -> impl Iterator<Item = (ClientOrderId, &Mine)> {
        self.open().filter(move |(_, m)| m.instrument == instrument)
    }

    pub fn apply(&mut self, input: &Input<'_>) -> Option<Change> {
        match *input {
            Input::Venue(Event::Order(e)) => self.event(e),
            Input::Refused {
                coid, what, reason, ..
            } => self.refused(coid, what, reason),
            _ => None,
        }
    }

    fn refused(&mut self, coid: ClientOrderId, what: Asked, reason: Text) -> Option<Change> {
        let m = *self.orders.get(&coid)?;
        match (what, m.state) {
            (Asked::Submit, State::Sent) => Some(self.end(coid, m, None, End::Refused(reason))),
            (Asked::Amend, State::Amending { back, .. })
            | (Asked::Cancel, State::Canceling { back }) => Some(self.set(
                coid,
                m,
                Mine {
                    state: back.state(),
                    ..m
                },
                None,
            )),
            _ => None,
        }
    }

    fn event(&mut self, e: &OrderEvent) -> Option<Change> {
        let coid = coid_of(e);
        let m = *self.orders.get(&coid)?;
        let next = match e {
            OrderEvent::Accepted { voi, .. } => Mine {
                voi: voi.or(m.voi),
                state: m.state.accepted(),
                ..m
            },
            OrderEvent::Unknown { .. } => Mine {
                state: State::Unknown,
                ..m
            },
            OrderEvent::Filled { fill, leaves, .. } => {
                let next = Mine {
                    filled: m.filled + fill.qty,
                    voi: fill.voi.or(m.voi),
                    state: m.state.accepted(),
                    ..m
                };
                if leaves.is_zero() {
                    return Some(self.end(coid, next, Some(*fill), End::Filled));
                }
                return Some(self.set(coid, m, next, Some(*fill)));
            }
            OrderEvent::Amended { px, qty, .. } => {
                let state = match m.state {
                    State::Amending { back, .. } => back.state(),
                    s => s,
                };
                let next = Mine {
                    kind: m.kind.amended(*px),
                    qty: *qty,
                    state: state.accepted(),
                    ..m
                };
                if next.leaves().is_zero() {
                    return Some(self.end(coid, next, None, End::Filled));
                }
                next
            }
            OrderEvent::AmendRejected { .. } => match m.state {
                State::Amending { back, .. } => Mine {
                    state: back.state(),
                    ..m
                },
                _ => m,
            },
            OrderEvent::CancelRejected { .. } => match m.state {
                State::Canceling { back } => Mine {
                    state: back.state(),
                    ..m
                },
                _ => m,
            },
            OrderEvent::Rejected { reason, .. } => {
                return Some(self.end(coid, m, None, End::Rejected(reason.clone())));
            }
            OrderEvent::Canceled { .. } => return Some(self.end(coid, m, None, End::Canceled)),
            OrderEvent::Expired { .. } => return Some(self.end(coid, m, None, End::Expired)),
            OrderEvent::Triggered { trigger, .. } => Mine {
                kind: m.kind.fired(m.side, *trigger).unwrap_or(m.kind),
                state: m.state.accepted(),
                ..m
            },
        };
        Some(self.set(coid, m, next, None))
    }

    fn set(&mut self, coid: ClientOrderId, was: Mine, next: Mine, fill: Option<Fill>) -> Change {
        self.orders.insert(coid, next);
        Change {
            coid,
            mine: next,
            from: was.state,
            fill,
            end: None,
        }
    }

    fn end(&mut self, coid: ClientOrderId, mine: Mine, fill: Option<Fill>, end: End) -> Change {
        let was = self.orders.remove(&coid).map_or(mine.state, |w| w.state);
        Change {
            coid,
            mine,
            from: was,
            fill,
            end: Some(end),
        }
    }
}

fn coid_of(e: &OrderEvent) -> ClientOrderId {
    match *e {
        OrderEvent::Accepted { coid, .. }
        | OrderEvent::Rejected { coid, .. }
        | OrderEvent::Unknown { coid, .. }
        | OrderEvent::Filled { coid, .. }
        | OrderEvent::Amended { coid, .. }
        | OrderEvent::AmendRejected { coid, .. }
        | OrderEvent::Canceled { coid, .. }
        | OrderEvent::Expired { coid, .. }
        | OrderEvent::CancelRejected { coid, .. }
        | OrderEvent::Triggered { coid, .. } => coid,
    }
}
