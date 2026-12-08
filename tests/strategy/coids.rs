use expect_test::expect;
use strategy::Coids;
use venue::Side;

use crate::common::{Rig, ask};

pub(crate) fn ids_continue_across_restarts() {
    let mut a = Coids::new(41);
    println!("first session: {} {}", a.take(), a.take());
    let mut r = Rig::new();
    r.coids = Coids::new(43);
    r.submit(ask("PERP", Side::Buy, "1", "50000"));
    r.submit(ask("PERP", Side::Buy, "1", "50000"));
    println!("restart from last seen + 1");
    let mut r = Rig::new();
    r.coids = Coids::new(45);
    r.submit(ask("PERP", Side::Buy, "1", "50000"));
    expect!(
        r"
        first session: c41 c42
        < submit c43 buy 1 PERP limit 50000 gtc post
        < submit c44 buy 1 PERP limit 50000 gtc post
        restart from last seen + 1
        < submit c45 buy 1 PERP limit 50000 gtc post
        "
    );
}
