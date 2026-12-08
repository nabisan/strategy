use std::fmt::Write;

use ledger::Ledger;
use time_ns::Time;

use crate::action::Action;
use crate::ctx::{Coids, Ctx};
use crate::input::Input;
use crate::strategy::Strategy;

#[derive(Debug)]
pub struct Script<S> {
    strategy: S,
    ledger: Ledger,
    coids: Coids,
    now: Time,
    out: Vec<Action>,
    log: String,
}

impl<S: Strategy> Script<S> {
    pub fn new(strategy: S, ledger: Ledger, coids: Coids) -> Script<S> {
        Script {
            strategy,
            ledger,
            coids,
            now: Time::from_unix_ns(0),
            out: Vec::new(),
            log: String::new(),
        }
    }

    pub fn at(&mut self, now: Time) {
        self.now = now;
    }

    pub fn ledger_mut(&mut self) -> &mut Ledger {
        &mut self.ledger
    }

    pub fn strategy(&self) -> &S {
        &self.strategy
    }

    pub fn feed(&mut self, input: &Input<'_>) -> &[Action] {
        self.out.clear();
        let mut ctx = Ctx {
            now: self.now,
            ledger: &self.ledger,
            coids: &mut self.coids,
        };
        self.strategy.step(&mut ctx, input, &mut self.out);
        writeln!(self.log, "> {input}").expect("string");
        for a in &self.out {
            writeln!(self.log, "< {a}").expect("string");
        }
        &self.out
    }

    pub fn transcript(&self) -> &str {
        &self.log
    }
}
