mod adopt;
mod coids;
mod common;
mod own;
mod random;
mod refused;
mod script;
mod unknown;

use adopt::adopt_our_open_orders;
use coids::ids_continue_across_restarts;
use own::{busy_and_foreign, cancel_all_in_coid_order, fills_before_ack, transitions};
use random::{own_matches_venue_orders, same_inputs_same_changes};
use refused::refused_requests_restore_state;
use script::ladder_transcript;
use unknown::unknown_held_until_evidence;

expect_test::main!(
    transitions,
    fills_before_ack,
    busy_and_foreign,
    cancel_all_in_coid_order,
    refused_requests_restore_state,
    unknown_held_until_evidence,
    adopt_our_open_orders,
    ids_continue_across_restarts,
    ladder_transcript,
    own_matches_venue_orders,
    same_inputs_same_changes,
);
