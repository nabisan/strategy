use crate::action::Action;
use crate::ctx::Ctx;
use crate::input::Input;

pub trait Strategy {
    fn step(&mut self, ctx: &mut Ctx<'_>, input: &Input<'_>, out: &mut Vec<Action>);
}
