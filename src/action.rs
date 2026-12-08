use time_ns::Time;
use venue::{Command, Text};

use crate::input::TimerId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Command(Command),
    Timer { id: TimerId, at: Time },
    CancelTimer(TimerId),
    Halt(Text),
}
