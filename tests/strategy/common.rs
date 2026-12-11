use ledger::{Applied, Entry, Ledger};
use strategy::{Action, Ask, Busy, Change, Coids, Ctx, End, Input, Own, State};
use time_ns::Time;
use venue::{
    Amount, ClientOrderId, Event, ExecId, Fill, Instrument, InstrumentId, InstrumentKind,
    Liquidity, Margin, OrderEvent, OrderKind, Px, Qty, Reject, Side, Symbol, Text, Tif, Ts, Value,
    VenueId, VenueOrderId,
};

pub(crate) fn sym(s: &str) -> Symbol {
    Symbol::new(s).expect("symbol")
}

pub(crate) fn id(s: &str) -> InstrumentId {
    InstrumentId {
        venue: VenueId(1),
        symbol: sym(s),
    }
}

pub(crate) fn at(ms: i64) -> Time {
    Time::from_unix_ns(1_800_000_000_000_000_000 + ms * 1_000_000)
}

pub(crate) fn ts(ms: i64) -> Ts {
    Ts {
        venue: Some(at(ms)),
        recv: at(ms),
    }
}

pub(crate) fn text(s: &str) -> Text {
    Text::new(s).expect("text")
}

pub(crate) fn c(n: u64) -> ClientOrderId {
    ClientOrderId(n)
}

pub(crate) fn voi(s: &str) -> VenueOrderId {
    VenueOrderId::new(s).expect("voi")
}

pub(crate) fn instrument(name: &str) -> Instrument {
    Instrument {
        id: id(name),
        kind: InstrumentKind::Perp,
        tick: Px::lit("0.5"),
        lot: Qty::lit("1"),
        min_qty: Qty::lit("1"),
        value: Value::Inverse(Amount::lit("10")),
        margin: Margin::Variation,
        base: sym("BTC"),
        quote: sym("USD"),
        settle: sym("BTC"),
        expiry: None,
    }
}

pub(crate) fn ledger() -> Ledger {
    let mut l = Ledger::new();
    let mut out = Vec::new();
    for name in ["PERP", "FUT"] {
        let e = Entry::Instrument(instrument(name));
        assert_eq!(l.apply(&e, &mut out), Ok(Applied::Booked));
    }
    l
}

pub(crate) fn ask(name: &str, side: Side, qty: &str, px: &str) -> Ask {
    Ask {
        instrument: id(name),
        side,
        qty: Qty::lit(qty),
        kind: OrderKind::Limit(Px::lit(px)),
        tif: Tif::Gtc,
        post_only: true,
        reduce_only: false,
    }
}

pub(crate) fn fill(coid: u64, name: &str, side: Side, qty: &str, px: &str, n: u32) -> Fill {
    Fill {
        instrument: id(name),
        side,
        voi: None,
        exec: ExecId::new(&format!("x{coid}.{n}")).expect("exec"),
        px: Px::lit(px),
        qty: Qty::lit(qty),
        fee: Amount::from_raw(0),
        fee_asset: sym("BTC"),
        liquidity: Liquidity::Maker,
        ts: ts(0),
    }
}

pub(crate) fn accepted(coid: u64, v: &str) -> OrderEvent {
    OrderEvent::Accepted {
        coid: c(coid),
        voi: Some(voi(v)),
        ts: ts(0),
    }
}

pub(crate) fn triggered(coid: u64, trigger: &str) -> OrderEvent {
    OrderEvent::Triggered {
        coid: c(coid),
        trigger: Px::lit(trigger),
        ts: ts(0),
    }
}

pub(crate) fn filled(coid: u64, qty: &str, leaves: &str) -> OrderEvent {
    OrderEvent::Filled {
        coid: c(coid),
        fill: fill(coid, "PERP", Side::Buy, qty, "50000", 0),
        leaves: Qty::lit(leaves),
    }
}

pub(crate) fn amended(coid: u64, px: &str, qty: &str) -> OrderEvent {
    OrderEvent::Amended {
        coid: c(coid),
        px: Px::lit(px),
        qty: Qty::lit(qty),
        ts: ts(0),
    }
}

pub(crate) fn unknown(coid: u64) -> OrderEvent {
    OrderEvent::Unknown {
        coid: c(coid),
        ts: ts(0),
    }
}

pub(crate) fn canceled(coid: u64) -> OrderEvent {
    OrderEvent::Canceled {
        coid: c(coid),
        ts: ts(0),
    }
}

pub(crate) fn expired(coid: u64) -> OrderEvent {
    OrderEvent::Expired {
        coid: c(coid),
        ts: ts(0),
    }
}

pub(crate) fn rejected(coid: u64) -> OrderEvent {
    OrderEvent::Rejected {
        coid: c(coid),
        reason: Reject::Venue {
            code: 10009,
            text: "not_enough_funds".to_owned(),
        },
        ts: ts(0),
    }
}

pub(crate) fn amend_rejected(coid: u64) -> OrderEvent {
    OrderEvent::AmendRejected {
        coid: c(coid),
        reason: Reject::Lost,
        ts: ts(0),
    }
}

pub(crate) fn cancel_rejected(coid: u64) -> OrderEvent {
    OrderEvent::CancelRejected {
        coid: c(coid),
        reason: Reject::Venue {
            code: 11044,
            text: "not_open_order".to_owned(),
        },
        ts: ts(0),
    }
}

pub(crate) fn num(x: Px) -> String {
    let s = x.to_string();
    let s = s.trim_end_matches('0');
    s.strip_suffix('.').unwrap_or(s).to_owned()
}

pub(crate) fn state(s: State) -> String {
    match s {
        State::Sent => "sent".to_owned(),
        State::Working => "working".to_owned(),
        State::Unknown => "unknown".to_owned(),
        State::Amending { back, .. } => {
            format!("amending back {}", format!("{back:?}").to_lowercase())
        }
        State::Canceling { back } => {
            format!("canceling back {}", format!("{back:?}").to_lowercase())
        }
    }
}

pub(crate) fn end(e: &End) -> String {
    match e {
        End::Filled => "filled".to_owned(),
        End::Canceled => "canceled".to_owned(),
        End::Expired => "expired".to_owned(),
        End::Rejected(r) => format!("rejected {r:?}"),
        End::Refused(t) => format!("refused {t}"),
    }
}

pub(crate) fn change(ch: Option<&Change>) {
    let Some(ch) = ch else {
        println!("  none");
        return;
    };
    let m = &ch.mine;
    let line = format!(
        "  {} {} -> {} qty {} filled {} leaves {}",
        ch.coid,
        state(ch.from),
        ch.end
            .as_ref()
            .map_or_else(|| state(m.state), |e| format!("end {}", end(e))),
        num(m.qty),
        num(m.filled),
        num(m.leaves())
    );
    match ch.fill {
        Some(f) => println!("{line} fill {}", num(f.qty)),
        None => println!("{line}"),
    }
}

pub(crate) fn busy(b: Busy) -> String {
    match b {
        Busy::Missing => "busy missing".to_owned(),
        Busy::In(s) => format!("busy in {}", state(s)),
    }
}

#[derive(Debug)]
pub(crate) struct Rig {
    pub(crate) own: Own,
    pub(crate) ledger: Ledger,
    pub(crate) coids: Coids,
    pub(crate) out: Vec<Action>,
}

impl Rig {
    pub(crate) fn new() -> Rig {
        Rig {
            own: Own::new(),
            ledger: ledger(),
            coids: Coids::new(1),
            out: Vec::new(),
        }
    }

    fn actions(&mut self) {
        for a in self.out.drain(..) {
            println!("< {a}");
        }
    }

    pub(crate) fn submit(&mut self, a: Ask) -> ClientOrderId {
        let mut ctx = Ctx {
            now: at(0),
            ledger: &self.ledger,
            coids: &mut self.coids,
        };
        let coid = self.own.submit(&mut ctx, a, &mut self.out);
        self.actions();
        coid
    }

    pub(crate) fn amend(&mut self, coid: u64, px: Option<&str>, qty: Option<&str>) {
        let r = self
            .own
            .amend(c(coid), px.map(Px::lit), qty.map(Qty::lit), &mut self.out);
        match r {
            Ok(()) => self.actions(),
            Err(b) => println!("amend c{coid}: {}", busy(b)),
        }
    }

    pub(crate) fn cancel(&mut self, coid: u64) {
        match self.own.cancel(c(coid), &mut self.out) {
            Ok(()) => self.actions(),
            Err(b) => println!("cancel c{coid}: {}", busy(b)),
        }
    }

    pub(crate) fn cancel_all(&mut self, name: Option<&str>) {
        self.own.cancel_all(name.map(id), &mut self.out);
        self.actions();
    }

    pub(crate) fn input(&mut self, input: &Input<'_>) -> Option<Change> {
        println!("> {input}");
        let ch = self.own.apply(input);
        change(ch.as_ref());
        ch
    }

    pub(crate) fn ev(&mut self, e: OrderEvent) -> Option<Change> {
        let e = Event::Order(e);
        self.input(&Input::Venue(&e))
    }

    pub(crate) fn open(&self) {
        let open: Vec<String> = self
            .own
            .open()
            .map(|(coid, m)| {
                let px = match m.kind {
                    OrderKind::Limit(p) => num(p),
                    OrderKind::Market => "market".to_owned(),
                    OrderKind::Stop { trigger, .. } => format!("stop {}", num(trigger)),
                    OrderKind::Trail { .. } => "trail".to_owned(),
                };
                format!(
                    "{coid} {} {} {} @ {px} filled {} {}",
                    m.side,
                    num(m.qty),
                    m.instrument,
                    num(m.filled),
                    state(m.state)
                )
            })
            .collect();
        println!("open: [{}]", open.join("; "));
    }
}
