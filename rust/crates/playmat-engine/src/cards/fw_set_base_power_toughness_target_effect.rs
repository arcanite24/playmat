//! `SetBasePowerToughnessTargetEffect(power, toughness, Duration.WhileOnBattlefield)` (Admiral Brass, Unsinkable):
//! sets each target permanent's base power and toughness while it remains on the battlefield (cleared automatically
//! on zone change). The transpiler handles `EndOfTurn`, `EndOfGame`, and `Custom` natively.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SetBasePowerToughnessTargetEffect", apply).args(&[
    "int_or_amount",
    "int_or_amount",
    "one_of:Duration.WhileOnBattlefield",
])];

/// Evaluates an `int_or_amount` argument (plain integer literal or serialized `Amount`).
fn parse_pt(game: &Game, cx: &EffectCx, i: usize) -> Option<i32> {
    cx.arg_int(i).or_else(|| cx.arg_amount(game, i))
}

/// Sets `base_pt` and its timestamp on each target permanent currently on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(p), Some(t)) = (parse_pt(game, cx, 0), parse_pt(game, cx, 1)) else {
        return Some(());
    };
    let at = game.timestamp();
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Battlefield {
            let ob = game.obj_mut(o);
            ob.base_pt = Some((p, t));
            ob.base_pt_at = at;
        }
    }
    Some(())
}
