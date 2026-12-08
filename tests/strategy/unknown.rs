use expect_test::expect;
use venue::Side;

use crate::common::{Rig, accepted, ask, cancel_rejected, canceled, filled, unknown};

pub(crate) fn unknown_held_until_evidence() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Buy, "10", "50000"));
    r.ev(unknown(1));
    r.amend(1, None, Some("5"));
    r.cancel(1);
    r.ev(cancel_rejected(1));
    r.ev(accepted(1, "v1"));
    r.submit(ask("PERP", Side::Buy, "3", "50000"));
    r.ev(unknown(2));
    r.ev(filled(2, "3", "0"));
    r.submit(ask("PERP", Side::Buy, "3", "50000"));
    r.cancel(3);
    r.ev(unknown(3));
    r.ev(canceled(3));
    r.ev(filled(3, "1", "2"));
    r.open();
    expect!(
        r"
        < submit c1 buy 10 PERP limit 50000 gtc post
        > unknown c1
          c1 sent -> unknown qty 10 filled 0 leaves 10
        amend c1: busy in unknown
        < cancel c1
        > cancel-rejected c1 venue 11044 not_open_order
          c1 canceling back unknown -> unknown qty 10 filled 0 leaves 10
        > accepted c1
          c1 unknown -> working qty 10 filled 0 leaves 10
        < submit c2 buy 3 PERP limit 50000 gtc post
        > unknown c2
          c2 sent -> unknown qty 3 filled 0 leaves 3
        > filled c2 3 @ 50000 leaves 0
          c2 unknown -> end filled qty 3 filled 3 leaves 0 fill 3
        < submit c3 buy 3 PERP limit 50000 gtc post
        < cancel c3
        > unknown c3
          c3 canceling back sent -> unknown qty 3 filled 0 leaves 3
        > canceled c3
          c3 unknown -> end canceled qty 3 filled 0 leaves 3
        > filled c3 1 @ 50000 leaves 2
          none
        open: [c1 buy 10 PERP @ 50000 filled 0 working]
        "
    );
}
