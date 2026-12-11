use std::fmt::{self, Display, Formatter, Write};

use venue::{
    AccountEvent, Basis, Command, Deny, Event, Gap, MarketEvent, Order, OrderEvent, OrderKind, Px,
    Reject, Report, SessionEvent, Stream, SubKey, Then, Tif,
};

use crate::action::Action;
use crate::input::{Asked, Input, TimerId};

struct Num(Px);

impl Display for Num {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut s = String::new();
        write!(s, "{}", self.0)?;
        let t = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.')
        } else {
            &s
        };
        f.write_str(t)
    }
}

impl Display for TimerId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "t{}", self.0)
    }
}

fn held(f: &mut Formatter<'_>, on: Basis, then: Then) -> fmt::Result {
    f.write_str(match on {
        Basis::Last => "",
        Basis::Mark => " on mark",
        Basis::Index => " on index",
    })?;
    match then {
        Then::Market => f.write_str(" then market"),
        Then::Within(d) => write!(f, " then within {}", Num(d)),
    }
}

fn kind(f: &mut Formatter<'_>, k: OrderKind) -> fmt::Result {
    match k {
        OrderKind::Limit(px) => write!(f, "limit {}", Num(px)),
        OrderKind::Market => f.write_str("market"),
        OrderKind::Stop { trigger, on, then } => {
            write!(f, "stop {}", Num(trigger))?;
            held(f, on, then)
        }
        OrderKind::Trail {
            gap,
            step,
            on,
            then,
        } => {
            match gap {
                Gap::Amount(a) => write!(f, "trail {}", Num(a))?,
                Gap::Fraction(x) => match x.checked_mul_int(100) {
                    Some(pct) => write!(f, "trail {} %", Num(pct))?,
                    None => write!(f, "trail {} of the price", Num(x))?,
                },
            }
            write!(f, " step {}", Num(step))?;
            held(f, on, then)
        }
    }
}

fn deny(d: Deny) -> &'static str {
    match d {
        Deny::NotReady => "not-ready",
        Deny::Duplicate => "duplicate",
        Deny::Unsupported => "unsupported",
        Deny::UnknownInstrument => "unknown-instrument",
        Deny::UnknownOrder => "unknown-order",
        Deny::NotLive => "not-live",
        Deny::Pending => "pending",
        Deny::BadQty => "bad-qty",
        Deny::BadPx => "bad-px",
        Deny::NoChange => "no-change",
        Deny::Budget => "budget",
    }
}

fn reject(f: &mut Formatter<'_>, r: &Reject) -> fmt::Result {
    match r {
        Reject::Venue { code, text } => write!(f, "venue {code} {text}"),
        Reject::Denied(d) => write!(f, "denied {}", deny(*d)),
        Reject::Lost => f.write_str("lost"),
    }
}

fn order(f: &mut Formatter<'_>, o: &Order) -> fmt::Result {
    write!(
        f,
        "submit {} {} {} {} ",
        o.coid,
        o.side,
        Num(o.qty),
        o.instrument
    )?;
    kind(f, o.kind)?;
    f.write_str(match o.tif {
        Tif::Gtc => " gtc",
        Tif::Ioc => " ioc",
        Tif::Fok => " fok",
    })?;
    if o.post_only {
        f.write_str(" post")?;
    }
    if o.reduce_only {
        f.write_str(" reduce")?;
    }
    Ok(())
}

fn sub(f: &mut Formatter<'_>, k: SubKey) -> fmt::Result {
    write!(f, "{} ", k.instrument)?;
    match k.stream {
        Stream::Quotes => f.write_str("quotes"),
        Stream::Trades => f.write_str("trades"),
        Stream::Book { depth } => write!(f, "book {depth}"),
    }
}

fn command(f: &mut Formatter<'_>, c: &Command) -> fmt::Result {
    match *c {
        Command::Submit(ref o) => order(f, o),
        Command::Amend { coid, px, qty } => {
            write!(f, "amend {coid}")?;
            if let Some(p) = px {
                write!(f, " px {}", Num(p))?;
            }
            if let Some(q) = qty {
                write!(f, " qty {}", Num(q))?;
            }
            Ok(())
        }
        Command::Cancel { coid } => write!(f, "cancel {coid}"),
        Command::CancelAll {
            instrument: Some(i),
        } => write!(f, "cancel-all {i}"),
        Command::CancelAll { instrument: None } => f.write_str("cancel-all"),
        Command::Subscribe(k) => {
            f.write_str("subscribe ")?;
            sub(f, k)
        }
        Command::Unsubscribe(k) => {
            f.write_str("unsubscribe ")?;
            sub(f, k)
        }
        Command::Snapshot => f.write_str("snapshot"),
    }
}

fn order_event(f: &mut Formatter<'_>, e: &OrderEvent) -> fmt::Result {
    match e {
        OrderEvent::Accepted { coid, .. } => write!(f, "accepted {coid}"),
        OrderEvent::Rejected { coid, reason, .. } => {
            write!(f, "rejected {coid} ")?;
            reject(f, reason)
        }
        OrderEvent::Unknown { coid, .. } => write!(f, "unknown {coid}"),
        OrderEvent::Filled { coid, fill, leaves } => write!(
            f,
            "filled {coid} {} @ {} leaves {}",
            Num(fill.qty),
            Num(fill.px),
            Num(*leaves)
        ),
        OrderEvent::Amended { coid, px, qty, .. } => {
            write!(f, "amended {coid} px {} qty {}", Num(*px), Num(*qty))
        }
        OrderEvent::AmendRejected { coid, reason, .. } => {
            write!(f, "amend-rejected {coid} ")?;
            reject(f, reason)
        }
        OrderEvent::Canceled { coid, .. } => write!(f, "canceled {coid}"),
        OrderEvent::Expired { coid, .. } => write!(f, "expired {coid}"),
        OrderEvent::CancelRejected { coid, reason, .. } => {
            write!(f, "cancel-rejected {coid} ")?;
            reject(f, reason)
        }
        OrderEvent::Triggered { coid, trigger, .. } => {
            write!(f, "triggered {coid} at {}", Num(*trigger))
        }
    }
}

fn side_of(f: &mut Formatter<'_>, s: Option<(Px, Px)>) -> fmt::Result {
    match s {
        Some((px, qty)) => write!(f, "{}x{}", Num(px), Num(qty)),
        None => f.write_str("-"),
    }
}

fn market(f: &mut Formatter<'_>, e: &MarketEvent) -> fmt::Result {
    match e {
        MarketEvent::Quote {
            instrument,
            bid,
            ask,
            ..
        } => {
            write!(f, "quote {instrument} ")?;
            side_of(f, *bid)?;
            f.write_str(" / ")?;
            side_of(f, *ask)
        }
        MarketEvent::Trade {
            instrument,
            px,
            qty,
            ..
        } => write!(f, "trade {instrument} {} @ {}", Num(*qty), Num(*px)),
        MarketEvent::Book {
            instrument,
            seq,
            snapshot,
            levels,
            ..
        } => write!(
            f,
            "book {instrument} seq {seq} {} levels {}",
            if *snapshot { "snapshot" } else { "update" },
            levels.len()
        ),
        MarketEvent::Gap { key, .. } => {
            f.write_str("gap ")?;
            sub(f, *key)
        }
    }
}

fn report(f: &mut Formatter<'_>, r: &Report) -> fmt::Result {
    match r {
        Report::Adopted(o) => write!(f, "report adopted {}", o.voi),
        Report::Foreign(o) => write!(f, "report foreign {}", o.voi),
        Report::ForeignFill(x) => write!(f, "report foreign-fill {}", x.exec),
        Report::FillGap { coid, venue, ours } => write!(
            f,
            "report fill-gap {coid} venue {} ours {}",
            Num(*venue),
            Num(*ours)
        ),
        Report::Snapshot(s) => write!(f, "report snapshot {}", s.id),
    }
}

fn account(f: &mut Formatter<'_>, a: &AccountEvent) -> fmt::Result {
    match a {
        AccountEvent::Funding { id, .. } => write!(f, "account funding {id}"),
        AccountEvent::Settlement { id, .. } => write!(f, "account settlement {id}"),
        AccountEvent::Delivery { id, .. } => write!(f, "account delivery {id}"),
        AccountEvent::Transfer { id, .. } => write!(f, "account transfer {id}"),
    }
}

fn session(f: &mut Formatter<'_>, s: &SessionEvent) -> fmt::Result {
    match s {
        SessionEvent::Up { .. } => f.write_str("session up"),
        SessionEvent::Down { why, .. } => write!(f, "session down {why}"),
        SessionEvent::Syncing { .. } => f.write_str("session syncing"),
        SessionEvent::Ready { .. } => f.write_str("session ready"),
    }
}

fn event(f: &mut Formatter<'_>, e: &Event) -> fmt::Result {
    match e {
        Event::Order(o) => order_event(f, o),
        Event::Market(m) => market(f, m),
        Event::Session(s) => session(f, s),
        Event::Report(r) => report(f, r),
        Event::Instrument(i) => write!(f, "instrument {}", i.id),
        Event::Account(a) => account(f, a),
    }
}

impl Display for Input<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match *self {
            Input::Start(s) => {
                f.write_str("start")?;
                for (i, o) in s.open.iter().enumerate() {
                    f.write_str(if i == 0 { " " } else { ", " })?;
                    match o.coid {
                        Some(c) => write!(f, "{c}")?,
                        None => f.write_str("-")?,
                    }
                    write!(f, " {} {} {} ", o.side, Num(o.qty), o.instrument)?;
                    kind(f, o.kind)?;
                    write!(f, " filled {}", Num(o.filled))?;
                }
                Ok(())
            }
            Input::Venue(e) => event(f, e),
            Input::Timer(id) => write!(f, "timer {id}"),
            Input::Refused { coid, what, reason } => {
                let w = match what {
                    Asked::Submit => "submit",
                    Asked::Amend => "amend",
                    Asked::Cancel => "cancel",
                };
                write!(f, "refused {w} {coid}: {reason}")
            }
            Input::Halted { reason } => write!(f, "halted {reason}"),
            Input::Reset => f.write_str("reset"),
        }
    }
}

impl Display for Action {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Action::Command(c) => command(f, c),
            Action::Timer { id, at } => write!(f, "timer {id} at {at}"),
            Action::CancelTimer(id) => write!(f, "cancel-timer {id}"),
            Action::Halt(reason) => write!(f, "halt {reason}"),
        }
    }
}
