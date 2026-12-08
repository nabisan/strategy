use expect_test::expect;
use ledger::{Applied, Entry};
use strategy::{Action, Ask, Coids, Ctx, Input, Own, Script, Start, State, Strategy, TimerId};
use time_ns::Span;
use venue::{
    Command, Event, InstrumentId, MarketEvent, Open, OrderEvent, OrderKind, Px, Qty, SessionEvent,
    Side, Stream, SubKey, Tif,
};

use crate::common::{accepted, at, c, fill, id, ledger, text, ts, voi};

#[derive(Debug)]
struct Ladder {
    own: Own,
    perp: InstrumentId,
}

impl Ladder {
    fn quote(&mut self, ctx: &mut Ctx<'_>, px: Px, out: &mut Vec<Action>) {
        let mine = self
            .own
            .on(self.perp)
            .find(|(_, m)| m.side == Side::Buy)
            .map(|(coid, m)| (coid, *m));
        match mine {
            None => {
                self.own.submit(
                    ctx,
                    Ask {
                        instrument: self.perp,
                        side: Side::Buy,
                        qty: Qty::lit("1"),
                        kind: OrderKind::Limit(px),
                        tif: Tif::Gtc,
                        post_only: true,
                        reduce_only: false,
                    },
                    out,
                );
            }
            Some((coid, m)) if m.state == State::Working && m.kind != OrderKind::Limit(px) => {
                self.own
                    .amend(coid, Some(px), None, out)
                    .expect("working order amends");
            }
            Some(_) => {}
        }
    }
}

impl Strategy for Ladder {
    fn step(&mut self, ctx: &mut Ctx<'_>, input: &Input<'_>, out: &mut Vec<Action>) {
        self.own.apply(input);
        match *input {
            Input::Start(s) => {
                self.own.adopt(s);
                let strays: Vec<_> = self
                    .own
                    .open()
                    .filter(|(_, m)| m.side == Side::Sell)
                    .map(|(coid, _)| coid)
                    .collect();
                for coid in strays {
                    self.own.cancel(coid, out).expect("adopted orders cancel");
                }
                out.push(Action::Command(Command::Subscribe(SubKey {
                    instrument: self.perp,
                    stream: Stream::Quotes,
                })));
                out.push(Action::Timer {
                    id: TimerId(1),
                    at: ctx.now.checked_add(Span::seconds(5)).expect("time"),
                });
            }
            Input::Venue(Event::Market(MarketEvent::Quote {
                instrument,
                bid: Some((px, _)),
                ..
            })) if *instrument == self.perp => self.quote(ctx, *px, out),
            Input::Venue(Event::Order(OrderEvent::Filled { .. })) => {
                if ctx.ledger.position(self.perp).qty >= Qty::lit("2") {
                    out.push(Action::Halt(text("max position")));
                }
            }
            Input::Timer(TimerId(1)) => self.own.cancel_all(Some(self.perp), out),
            Input::Halted { .. } => {
                self.own.cancel_all(None, out);
                out.push(Action::CancelTimer(TimerId(1)));
            }
            _ => {}
        }
    }
}

fn quote(bid: &str) -> Event {
    Event::Market(MarketEvent::Quote {
        instrument: id("PERP"),
        bid: Some((Px::lit(bid), Qty::lit("100"))),
        ask: Some((Px::lit("50010"), Qty::lit("100"))),
        ts: ts(0),
    })
}

fn run() -> String {
    let mut s = Script::new(
        Ladder {
            own: Own::new(),
            perp: id("PERP"),
        },
        ledger(),
        Coids::new(8),
    );
    let start = Start {
        open: vec![Open {
            coid: Some(c(7)),
            voi: voi("v7"),
            instrument: id("PERP"),
            side: Side::Sell,
            kind: OrderKind::Limit(Px::lit("51000")),
            qty: Qty::lit("1"),
            filled: Qty::default(),
        }],
    };
    s.at(at(0));
    s.feed(&Input::Start(&start));
    s.feed(&Input::Venue(&Event::Session(SessionEvent::Ready {
        ts: ts(0),
    })));
    s.feed(&Input::Venue(&quote("50000")));
    s.feed(&Input::Venue(&quote("50001")));
    s.feed(&Input::Venue(&Event::Order(accepted(8, "v8"))));
    s.feed(&Input::Venue(&quote("50002")));
    for n in 0..2 {
        let f = fill(8, "PERP", Side::Buy, "1", "50002", n);
        let mut booked = Vec::new();
        assert_eq!(
            s.ledger_mut().apply(&Entry::Fill(f), &mut booked),
            Ok(Applied::Booked)
        );
        let leaves = if n == 0 { "1" } else { "0" };
        let e = Event::Order(OrderEvent::Filled {
            coid: c(8),
            fill: f,
            leaves: Qty::lit(leaves),
        });
        if n == 0 {
            s.feed(&Input::Venue(&Event::Order(OrderEvent::Amended {
                coid: c(8),
                px: Px::lit("50002"),
                qty: Qty::lit("2"),
                ts: ts(0),
            })));
        }
        s.feed(&Input::Venue(&e));
    }
    s.feed(&Input::Halted {
        reason: text("engine max position"),
    });
    s.at(at(5000));
    s.feed(&Input::Timer(TimerId(1)));
    s.transcript().to_owned()
}

pub(crate) fn ladder_transcript() {
    let first = run();
    print!("{first}");
    assert_eq!(first, run(), "same inputs, same actions");
    expect!(
        r"
        > start c7 sell 1 PERP limit 51000 filled 0
        < cancel c7
        < subscribe PERP quotes
        < timer t1 at 2027-01-15T08:00:05.000000000Z
        > session ready
        > quote PERP 50000x100 / 50010x100
        < submit c8 buy 1 PERP limit 50000 gtc post
        > quote PERP 50001x100 / 50010x100
        > accepted c8
        > quote PERP 50002x100 / 50010x100
        < amend c8 px 50002
        > amended c8 px 50002 qty 2
        > filled c8 1 @ 50002 leaves 1
        > filled c8 1 @ 50002 leaves 0
        < halt max position
        > halted engine max position
        < cancel-timer t1
        > timer t1
        "
    );
}
