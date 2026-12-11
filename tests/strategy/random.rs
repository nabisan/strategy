use std::collections::BTreeMap;
use std::fmt::Write;

use expect_test::expect;
use ledger::Ledger;
use strategy::{Action, Ask, Asked, Back, Change, Coids, Ctx, End, Input, Own, State};
use time_ns::Span;
use venue::budget::Budget;
use venue::orders::{Fact, Gate, Orders, State as Venue};
use venue::{
    Address, Amend, Caps, ClientOrderId, Command, Flags, Instrument, Kinds, OrderKind, Out, Px,
    Qty, Side, Tif,
};

use crate::common::{at, fill, instrument, ledger, text, voi};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn odds(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

fn caps() -> Caps {
    Caps {
        kinds: Kinds {
            market: true,
            ioc: true,
            fok: true,
            stop: false,
            trail: false,
        },
        flags: Flags {
            post_only: true,
            reduce_only: true,
        },
        amend: Amend::InPlace,
        address: Address::ClientId,
        cancel_all: true,
        sep: venue::Sep::Dash,
    }
}

struct Run {
    rng: Rng,
    own: Own,
    orders: Orders,
    ledger: Ledger,
    coids: Coids,
    inst: Instrument,
    budget: Budget,
    out: Out,
    actions: Vec<Action>,
    now: i64,
    execs: u32,
    log: String,
    seen: BTreeMap<&'static str, u32>,
}

fn base(s: State) -> Back {
    match s {
        State::Sent => Back::Sent,
        State::Working => Back::Working,
        State::Unknown => Back::Unknown,
        State::Amending { back, .. } | State::Canceling { back } => back,
    }
}

impl Run {
    fn new(seed: u64) -> Run {
        Run {
            rng: Rng(seed),
            own: Own::new(),
            orders: Orders::new(Span::seconds(2)),
            ledger: ledger(),
            coids: Coids::new(1),
            inst: instrument("PERP"),
            budget: Budget::unlimited(),
            out: Out::default(),
            actions: Vec::new(),
            now: 0,
            execs: 0,
            log: String::new(),
            seen: BTreeMap::new(),
        }
    }

    fn deliver(&mut self) {
        let events = std::mem::take(&mut self.out.events);
        assert!(
            self.out.close.is_empty(),
            "venue fault {:?}",
            self.out.close
        );
        for e in &events {
            let ch = self.own.apply(&Input::Venue(e));
            self.tally(ch.as_ref());
            writeln!(self.log, "{e:?} -> {ch:?}").expect("string");
        }
    }

    fn tally(&mut self, ch: Option<&Change>) {
        let Some(ch) = ch else {
            *self.seen.entry("none").or_default() += 1;
            return;
        };
        let k = match (&ch.end, ch.mine.state) {
            (Some(End::Filled), _) => "end filled",
            (Some(End::Canceled), _) => "end canceled",
            (Some(End::Expired), _) => "end expired",
            (Some(End::Rejected(_)), _) => "end rejected",
            (Some(End::Refused(_)), _) => "end refused",
            (None, State::Sent) => "to sent",
            (None, State::Working) => "to working",
            (None, State::Unknown) => "to unknown",
            (None, State::Amending { .. }) => "to amending",
            (None, State::Canceling { .. }) => "to canceling",
        };
        *self.seen.entry(k).or_default() += 1;
    }

    fn live_coid(&mut self) -> Option<ClientOrderId> {
        let live: Vec<ClientOrderId> = self.orders.live().map(|e| e.order.coid).collect();
        if live.is_empty() {
            return None;
        }
        Some(live[usize::try_from(self.rng.below(live.len() as u64)).expect("small")])
    }

    fn command(&mut self, a: Action) {
        let Action::Command(cmd) = a else {
            return;
        };
        let now = at(self.now);
        let mut g = Gate {
            caps: caps(),
            instrument: Some(&self.inst),
            ready: true,
            budget: &mut self.budget,
        };
        let refuse = self.rng.odds(8);
        let (coid, what) = match cmd {
            Command::Submit(o) => (o.coid, Asked::Submit),
            Command::Amend { coid, .. } => (coid, Asked::Amend),
            Command::Cancel { coid } => (coid, Asked::Cancel),
            _ => return,
        };
        if refuse {
            let ch = self.own.apply(&Input::Refused {
                coid,
                what,
                reason: text("risk"),
            });
            self.tally(ch.as_ref());
            writeln!(self.log, "refused {coid} -> {ch:?}").expect("string");
            return;
        }
        match cmd {
            Command::Submit(o) => {
                self.orders.submit(now, o, &mut g, &mut self.out);
            }
            Command::Amend { coid, px, qty } => {
                self.orders.amend(now, coid, px, qty, &mut g, &mut self.out);
            }
            Command::Cancel { coid } => {
                self.orders.cancel(now, coid, &mut g, &mut self.out);
            }
            _ => {}
        }
        self.deliver();
    }

    fn strategy(&mut self) {
        let mut actions = std::mem::take(&mut self.actions);
        match self.rng.below(4) {
            0 => {
                let mut ctx = Ctx {
                    now: at(self.now),
                    ledger: &self.ledger,
                    coids: &mut self.coids,
                };
                let qty = Qty::from_raw(
                    i64::try_from(1 + self.rng.below(5)).expect("small") * 1_000_000_000,
                );
                let px = Px::lit("50000");
                self.own.submit(
                    &mut ctx,
                    Ask {
                        instrument: self.inst.id,
                        side: if self.rng.odds(2) {
                            Side::Buy
                        } else {
                            Side::Sell
                        },
                        qty,
                        kind: OrderKind::Limit(px),
                        tif: Tif::Gtc,
                        post_only: false,
                        reduce_only: false,
                    },
                    &mut actions,
                );
            }
            1 => {
                if let Some(coid) = self.live_coid() {
                    let filled = self.own.get(coid).map_or(Qty::default(), |m| m.filled);
                    let qty = filled + Qty::lit("1") + Qty::lit("1");
                    let px = if self.rng.odds(2) {
                        Some(Px::lit("50000.5"))
                    } else {
                        None
                    };
                    if self.own.amend(coid, px, Some(qty), &mut actions).is_err() {
                        writeln!(self.log, "amend {coid} busy").expect("string");
                    }
                }
            }
            2 => {
                if let Some(coid) = self.live_coid()
                    && self.own.cancel(coid, &mut actions).is_err()
                {
                    writeln!(self.log, "cancel {coid} busy").expect("string");
                }
            }
            _ => self.own.cancel_all(None, &mut actions),
        }
        for a in actions.drain(..) {
            writeln!(self.log, "action {a:?}").expect("string");
            self.command(a);
        }
        self.actions = actions;
    }

    fn venue(&mut self) {
        let now = at(self.now);
        let Some(coid) = self.live_coid() else {
            return;
        };
        let e = *self.orders.get(coid).expect("live");
        let v = voi(&format!("v{}", coid.0));
        let fact = match self.rng.below(8) {
            0 => Fact::Ack {
                coid,
                voi: v,
                venue_ts: None,
            },
            1 => Fact::Nack {
                coid,
                code: 1,
                text: "no".to_owned(),
                venue_ts: None,
            },
            2 => {
                self.execs += 1;
                let leaves = e.leaves();
                let one = Qty::lit("1");
                let qty = if self.rng.odds(2) || leaves <= one {
                    leaves
                } else {
                    one
                };
                Fact::Fill {
                    coid: Some(coid),
                    fill: fill(coid.0, "PERP", e.order.side, &num(qty), "50000", self.execs),
                }
            }
            3 => Fact::Canceled {
                coid: Some(coid),
                voi: None,
                venue_ts: None,
            },
            4 => Fact::Expired {
                coid: Some(coid),
                voi: None,
                venue_ts: None,
            },
            5 => Fact::Amended {
                coid: Some(coid),
                voi: None,
                px: Px::lit("50001"),
                qty: e.filled + Qty::lit("1"),
                venue_ts: None,
            },
            6 => Fact::AmendNack {
                coid,
                code: 2,
                text: "no".to_owned(),
            },
            _ => Fact::CancelNack {
                coid,
                code: 3,
                text: "no".to_owned(),
            },
        };
        writeln!(self.log, "fact {fact:?}").expect("string");
        self.orders.apply(fact, now, &mut self.out);
        self.deliver();
    }

    fn step(&mut self) {
        self.now += i64::try_from(self.rng.below(800)).expect("small");
        match self.rng.below(10) {
            0..=3 => self.strategy(),
            4..=8 => self.venue(),
            _ => {
                if self.rng.odds(3) {
                    self.orders.down(at(self.now), &mut self.out);
                } else {
                    self.orders.tick(at(self.now), &mut self.out);
                }
                self.deliver();
            }
        }
        self.check();
    }

    fn check(&self) {
        let venue: Vec<_> = self.orders.live().collect();
        let own: Vec<_> = self.own.open().collect();
        assert_eq!(
            own.iter().map(|(coid, _)| *coid).collect::<Vec<_>>(),
            venue.iter().map(|e| e.order.coid).collect::<Vec<_>>(),
            "open sets\n{}",
            self.log
        );
        for ((coid, m), e) in own.iter().zip(&venue) {
            assert_eq!(m.filled, e.filled, "{coid} filled\n{}", self.log);
            assert_eq!(m.qty, e.order.qty, "{coid} qty\n{}", self.log);
            assert_eq!(m.leaves(), e.leaves(), "{coid} leaves\n{}", self.log);
            let want = match e.state {
                Venue::Sent => Back::Sent,
                Venue::Working => Back::Working,
                Venue::Unknown => Back::Unknown,
                Venue::Done => unreachable!("live"),
            };
            assert_eq!(base(m.state), want, "{coid} state\n{}", self.log);
            assert!(m.filled <= m.qty, "{coid} overfilled");
        }
    }
}

fn num(q: Qty) -> String {
    crate::common::num(q)
}

const SEEDS: [u64; 10] = [
    0x9E37_79B9_7F4A_7C15,
    1,
    2,
    3,
    42,
    7_777,
    65_537,
    123_456_789,
    0xDEAD_BEEF,
    0x0123_4567_89AB_CDEF,
];

pub(crate) fn own_matches_venue_orders() {
    let mut steps = 0;
    let mut seen: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in SEEDS {
        let mut r = Run::new(seed);
        for _ in 0..3000 {
            r.step();
            steps += 1;
        }
        for (k, n) in r.seen {
            *seen.entry(k).or_default() += n;
        }
    }
    println!("{steps} steps over {} seeds", SEEDS.len());
    for (k, n) in seen {
        println!("{k}: {}", if n > 0 { "seen" } else { "never" });
    }
    expect!(
        r"
        30000 steps over 10 seeds
        end canceled: seen
        end expired: seen
        end filled: seen
        end refused: seen
        end rejected: seen
        to amending: seen
        to canceling: seen
        to sent: seen
        to unknown: seen
        to working: seen
        "
    );
}

pub(crate) fn same_inputs_same_changes() {
    let mut a = Run::new(99);
    let mut b = Run::new(99);
    for _ in 0..2000 {
        a.step();
        b.step();
    }
    assert_eq!(a.log, b.log);
    println!("equal logs: {} lines", a.log.lines().count());
    expect!("equal logs: 1558 lines");
}
