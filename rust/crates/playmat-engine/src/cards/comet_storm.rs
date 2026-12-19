//! Comet Storm: "Multikicker {1}. Choose any target, then choose another target for each time this spell was kicked.
//! Comet Storm deals X damage to each of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CometStorm.CometStormEffect", apply)];

/// Deals X damage to each still-legal target across all target groups.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage <= 0 {
        return Some(());
    }
    for target in cx.legal.iter().flatten().copied() {
        let valid = match target {
            Target::Player(_) => true,
            Target::Obj(o) => game.obj(o).zone == Zone::Battlefield,
        };
        if valid {
            deal_damage(game, cx.source_id(), target, damage, false);
        }
    }
    Some(())
}
