use expect_test::expect;
use strategy::Ask;
use venue::{Basis, Gap, OrderKind, Px, Side, Then};

use crate::common::{Rig, accepted, amended, ask, canceled, filled, triggered};

fn held(side: Side, qty: &str, kind: OrderKind) -> Ask {
    Ask {
        kind,
        post_only: false,
        ..ask("PERP", side, qty, "0")
    }
}

fn stop(trigger: &str, on: Basis, then: Then) -> OrderKind {
    OrderKind::Stop {
        trigger: Px::lit(trigger),
        on,
        then,
    }
}

pub(crate) fn stop_amended_and_fired() {
    let mut r = Rig::new();
    let within = Then::Within(Px::lit("10"));
    r.submit(held(Side::Sell, "10", stop("49000", Basis::Last, within)));
    r.ev(accepted(1, "v1"));
    r.amend(1, Some("49500"), None);
    r.ev(amended(1, "49500", "10"));
    r.open();
    r.ev(triggered(1, "49500"));
    r.open();
    r.amend(1, Some("49400"), None);
    r.ev(amended(1, "49400", "10"));
    r.open();
    r.ev(filled(1, "10", "0"));
    r.open();
    expect!(
        r"
        < submit c1 sell 10 PERP stop 49000 then within 10 gtc
        > accepted c1
          c1 sent -> working qty 10 filled 0 leaves 10
        < amend c1 px 49500
        > amended c1 px 49500 qty 10
          c1 amending back working -> working qty 10 filled 0 leaves 10
        open: [c1 sell 10 PERP @ stop 49500 filled 0 working]
        > triggered c1 at 49500
          c1 working -> working qty 10 filled 0 leaves 10
        open: [c1 sell 10 PERP @ 49490 filled 0 working]
        < amend c1 px 49400
        > amended c1 px 49400 qty 10
          c1 amending back working -> working qty 10 filled 0 leaves 10
        open: [c1 sell 10 PERP @ 49400 filled 0 working]
        > filled c1 10 @ 50000 leaves 0
          c1 working -> end filled qty 10 filled 10 leaves 0 fill 10
        open: []
        "
    );
}

pub(crate) fn trail_and_market_stop() {
    let mut r = Rig::new();
    let trail = OrderKind::Trail {
        gap: Gap::Fraction(Px::lit("0.05")),
        step: Px::lit("0"),
        on: Basis::Last,
        then: Then::Within(Px::lit("10")),
    };
    r.submit(held(Side::Sell, "10", trail));
    r.ev(accepted(1, "v1"));
    r.amend(1, None, Some("12"));
    r.ev(amended(1, "47500", "12"));
    r.open();
    r.ev(triggered(1, "48000"));
    r.open();
    r.cancel(1);
    r.ev(canceled(1));
    let amount = OrderKind::Trail {
        gap: Gap::Amount(Px::lit("500")),
        step: Px::lit("50"),
        on: Basis::Index,
        then: Then::Market,
    };
    r.submit(held(Side::Sell, "10", amount));
    r.submit(held(
        Side::Buy,
        "10",
        stop("51000", Basis::Mark, Then::Market),
    ));
    r.ev(triggered(3, "51000"));
    r.open();
    expect!(
        r"
        < submit c1 sell 10 PERP trail 5 % step 0 then within 10 gtc
        > accepted c1
          c1 sent -> working qty 10 filled 0 leaves 10
        < amend c1 qty 12
        > amended c1 px 47500 qty 12
          c1 amending back working -> working qty 12 filled 0 leaves 12
        open: [c1 sell 12 PERP @ trail filled 0 working]
        > triggered c1 at 48000
          c1 working -> working qty 12 filled 0 leaves 12
        open: [c1 sell 12 PERP @ 47990 filled 0 working]
        < cancel c1
        > canceled c1
          c1 canceling back working -> end canceled qty 12 filled 0 leaves 12
        < submit c2 sell 10 PERP trail 500 step 50 on index then market gtc
        < submit c3 buy 10 PERP stop 51000 on mark then market gtc
        > triggered c3 at 51000
          c3 sent -> working qty 10 filled 0 leaves 10
        open: [c2 sell 10 PERP @ trail filled 0 sent; c3 buy 10 PERP @ market filled 0 working]
        "
    );
}
