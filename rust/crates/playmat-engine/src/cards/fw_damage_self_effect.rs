//! `DamageSelfEffect(amount)`: "{this} deals `amount` damage to itself"
//! (Vrondiss, Rage of Ancients; Stuffy Doll).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DamageSelfEffect", apply).args(&["int"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.arg_int(0)?;
    let src = cx.source_id();
    if cx.source_on_battlefield(game) {
        deal_damage(game, src, Target::Obj(src), amount, false);
    }
    Some(())
}
