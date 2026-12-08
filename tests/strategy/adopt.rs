use expect_test::expect;
use strategy::{Input, Start};
use venue::{Open, OrderKind, Px, Qty, Side};

use crate::common::{Rig, c, filled, id, voi};

fn open(coid: Option<u64>, v: &str, side: Side, qty: &str, px: &str, done: &str) -> Open {
    Open {
        coid: coid.map(c),
        voi: voi(v),
        instrument: id("PERP"),
        side,
        kind: OrderKind::Limit(Px::lit(px)),
        qty: Qty::lit(qty),
        filled: Qty::lit(done),
    }
}

pub(crate) fn adopt_our_open_orders() {
    let mut r = Rig::new();
    let start = Start {
        open: vec![
            open(Some(5), "v5", Side::Buy, "10", "49000", "4"),
            open(None, "vx", Side::Sell, "3", "52000", "0"),
            open(Some(7), "v7", Side::Sell, "2", "51000", "0"),
        ],
    };
    r.input(&Input::Start(&start));
    r.own.adopt(&start);
    r.open();
    r.own.adopt(&start);
    r.open();
    r.ev(filled(5, "6", "0"));
    r.cancel(7);
    r.open();
    expect!(
        r"
        > start c5 buy 10 PERP limit 49000 filled 4, - sell 3 PERP limit 52000 filled 0, c7 sell 2 PERP limit 51000 filled 0
          none
        open: [c5 buy 10 PERP @ 49000 filled 4 working; c7 sell 2 PERP @ 51000 filled 0 working]
        open: [c5 buy 10 PERP @ 49000 filled 4 working; c7 sell 2 PERP @ 51000 filled 0 working]
        > filled c5 6 @ 50000 leaves 0
          c5 working -> end filled qty 10 filled 10 leaves 0 fill 6
        < cancel c7
        open: [c7 sell 2 PERP @ 51000 filled 0 canceling back working]
        "
    );
}
