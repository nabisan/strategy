use expect_test::expect;
use strategy::{Asked, Input};
use venue::Side;

use crate::common::{Rig, accepted, amend_rejected, ask, c, cancel_rejected, filled, text};

fn refused(r: &mut Rig, coid: u64, what: Asked, why: &str) {
    r.input(&Input::Refused {
        coid: c(coid),
        what,
        reason: text(why),
    });
}

pub(crate) fn refused_requests_restore_state() {
    let mut r = Rig::new();
    r.submit(ask("PERP", Side::Buy, "10", "50000"));
    refused(&mut r, 1, Asked::Submit, "position");
    r.submit(ask("PERP", Side::Buy, "10", "50000"));
    r.cancel(2);
    refused(&mut r, 2, Asked::Cancel, "not ready");
    r.ev(accepted(2, "v2"));
    r.amend(2, None, Some("20"));
    refused(&mut r, 2, Asked::Amend, "position");
    r.amend(2, None, Some("20"));
    r.cancel(2);
    refused(&mut r, 2, Asked::Cancel, "not ready");
    refused(&mut r, 2, Asked::Submit, "late");
    r.amend(2, None, Some("12"));
    r.ev(amend_rejected(2));
    r.cancel(2);
    r.ev(cancel_rejected(2));
    r.ev(filled(2, "10", "0"));
    r.open();
    expect!(
        r"
        < submit c1 buy 10 PERP limit 50000 gtc post
        > refused submit c1: position
          c1 sent -> end refused position qty 10 filled 0 leaves 10
        < submit c2 buy 10 PERP limit 50000 gtc post
        < cancel c2
        > refused cancel c2: not ready
          c2 canceling back sent -> sent qty 10 filled 0 leaves 10
        > accepted c2
          c2 sent -> working qty 10 filled 0 leaves 10
        < amend c2 qty 20
        > refused amend c2: position
          c2 amending back working -> working qty 10 filled 0 leaves 10
        < amend c2 qty 20
        < cancel c2
        > refused cancel c2: not ready
          c2 canceling back working -> working qty 10 filled 0 leaves 10
        > refused submit c2: late
          none
        < amend c2 qty 12
        > amend-rejected c2 lost
          c2 amending back working -> working qty 10 filled 0 leaves 10
        < cancel c2
        > cancel-rejected c2 venue 11044 not_open_order
          c2 canceling back working -> working qty 10 filled 0 leaves 10
        > filled c2 10 @ 50000 leaves 0
          c2 working -> end filled qty 10 filled 10 leaves 0 fill 10
        open: []
        "
    );
}
