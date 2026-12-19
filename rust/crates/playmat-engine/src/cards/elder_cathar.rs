//! Elder Cathar: "When Elder Cathar dies, put a +1/+1 counter on target creature you control. If that creature is a
//! Human, put two +1/+1 counters on it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElderCathar.ElderCatharAddCountersTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else { return Some(()) };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    let n = if game.has_subtype(p, "Human") { 2 } else { 1 };
    put_counters(game, p, "+1/+1", n, cx.controller());
    Some(())
}
