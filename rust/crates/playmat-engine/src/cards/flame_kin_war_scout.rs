//! Flame-Kin War Scout: "When another creature enters, sacrifice Flame-Kin War Scout. If you do, Flame-Kin War Scout
//! deals 4 damage to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlameKinWarScout.FlameKinWarScourEffect", apply)];

/// Sacrifices the source permanent if it is still on the battlefield; if sacrificed, deals 4 damage to the entering
/// creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = cx.source.1;
    sacrifice(game, src);
    if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == zcc {
        return Some(());
    }
    if let Some(t) = cx.obj(0) {
        deal_damage(game, src, Target::Obj(t), 4, false);
    }
    Some(())
}
