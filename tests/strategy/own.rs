use expect_test::expect;
use venue::Side;

use crate::common::{Rig, accepted, amended, ask, canceled, expired, filled, rejected};

pub(crate) fn transitions() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Buy, "10", "50000"));
    r.open();
    r.ev(accepted(1, "v1"));
    r.ev(filled(1, "3", "7"));
    r.amend(1, None, Some("12"));
    r.open();
    r.ev(amended(1, "50000", "12"));
    r.amend(1, Some("50010"), None);
    r.ev(amended(1, "50010", "12"));
    r.cancel(1);
    r.ev(canceled(1));
    r.open();
    expect!(
        r"
        < submit c1 buy 10 PERP limit 50000 gtc post
        open: [c1 buy 10 PERP @ 50000 filled 0 sent]
        > accepted c1
          c1 sent -> working qty 10 filled 0 leaves 10
        > filled c1 3 @ 50000 leaves 7
          c1 working -> working qty 10 filled 3 leaves 7 fill 3
        < amend c1 qty 12
        open: [c1 buy 10 PERP @ 50000 filled 3 amending back working]
        > amended c1 px 50000 qty 12
          c1 amending back working -> working qty 12 filled 3 leaves 9
        < amend c1 px 50010
        > amended c1 px 50010 qty 12
          c1 amending back working -> working qty 12 filled 3 leaves 9
        < cancel c1
        > canceled c1
          c1 canceling back working -> end canceled qty 12 filled 3 leaves 9
        open: []
        "
    );
}

pub(crate) fn fills_before_ack() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Buy, "10", "50000"));
    r.submit(ask("PERP", Side::Buy, "4", "50000"));
    r.ev(filled(1, "2", "8"));
    r.ev(filled(2, "4", "0"));
    r.ev(amended(1, "50000", "2"));
    r.open();
    expect!(
        r"
        < submit c1 buy 10 PERP limit 50000 gtc post
        < submit c2 buy 4 PERP limit 50000 gtc post
        > filled c1 2 @ 50000 leaves 8
          c1 sent -> working qty 10 filled 2 leaves 8 fill 2
        > filled c2 4 @ 50000 leaves 0
          c2 sent -> end filled qty 4 filled 4 leaves 0 fill 4
        > amended c1 px 50000 qty 2
          c1 working -> end filled qty 2 filled 2 leaves 0
        open: []
        "
    );
}

pub(crate) fn busy_and_foreign() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Sell, "5", "51000"));
    r.amend(1, None, Some("6"));
    r.ev(accepted(1, "v1"));
    r.amend(1, None, Some("6"));
    r.amend(1, None, Some("7"));
    r.cancel(1);
    r.cancel(1);
    r.amend(9, None, Some("1"));
    r.cancel(9);
    r.ev(filled(42, "1", "0"));
    r.ev(canceled(1));
    r.ev(canceled(1));
    r.submit(ask("PERP", Side::Sell, "5", "51000"));
    r.ev(rejected(2));
    r.submit(ask("PERP", Side::Sell, "5", "51000"));
    r.ev(accepted(3, "v3"));
    r.ev(expired(3));
    expect!(
        r#"
        < submit c1 sell 5 PERP limit 51000 gtc post
        amend c1: busy in sent
        > accepted c1
          c1 sent -> working qty 5 filled 0 leaves 5
        < amend c1 qty 6
        amend c1: busy in amending back working
        < cancel c1
        cancel c1: busy in canceling back working
        amend c9: busy missing
        cancel c9: busy missing
        > filled c42 1 @ 50000 leaves 0
          none
        > canceled c1
          c1 canceling back working -> end canceled qty 5 filled 0 leaves 5
        > canceled c1
          none
        < submit c2 sell 5 PERP limit 51000 gtc post
        > rejected c2 venue 10009 not_enough_funds
          c2 sent -> end rejected Venue { code: 10009, text: "not_enough_funds" } qty 5 filled 0 leaves 5
        < submit c3 sell 5 PERP limit 51000 gtc post
        > accepted c3
          c3 sent -> working qty 5 filled 0 leaves 5
        > expired c3
          c3 working -> end expired qty 5 filled 0 leaves 5
        "#
    );
}

pub(crate) fn cancel_all_in_coid_order() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Buy, "1", "50000"));
    r.submit(ask("FUT", Side::Buy, "1", "50100"));
    r.submit(ask("PERP", Side::Sell, "1", "50500"));
    r.submit(ask("PERP", Side::Sell, "1", "50600"));
    r.ev(accepted(3, "v3"));
    r.cancel(4);
    r.cancel_all(Some("PERP"));
    r.open();
    r.cancel_all(None);
    r.open();
    expect!(
        r"
        < submit c1 buy 1 PERP limit 50000 gtc post
        < submit c2 buy 1 FUT limit 50100 gtc post
        < submit c3 sell 1 PERP limit 50500 gtc post
        < submit c4 sell 1 PERP limit 50600 gtc post
        > accepted c3
          c3 sent -> working qty 1 filled 0 leaves 1
        < cancel c4
        < cancel c1
        < cancel c3
        open: [c1 buy 1 PERP @ 50000 filled 0 canceling back sent; c2 buy 1 FUT @ 50100 filled 0 sent; c3 sell 1 PERP @ 50500 filled 0 canceling back working; c4 sell 1 PERP @ 50600 filled 0 canceling back sent]
        < cancel c2
        open: [c1 buy 1 PERP @ 50000 filled 0 canceling back sent; c2 buy 1 FUT @ 50100 filled 0 canceling back sent; c3 sell 1 PERP @ 50500 filled 0 canceling back working; c4 sell 1 PERP @ 50600 filled 0 canceling back sent]
        "
    );
}
