//! Light Up the Night: "Light Up the Night deals X damage to any target. It deals X plus 1 damage instead if that
//! target is a creature or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LightUpTheNight.LightUpTheNightEffect", apply)];

/// Deals X damage to the target, or X + 1 damage if the target is a creature or planeswalker.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut damage = cx.item.x;
    match cx.target(0) {
        Some(Target::Player(p)) => {
            deal_damage(game, cx.source_id(), Target::Player(p), damage, false);
        }
        Some(Target::Obj(o)) if game.obj(o).zone == Zone::Battlefield => {
            if game.has_type(o, CardType::Creature) || game.has_type(o, CardType::Planeswalker) {
                damage += 1;
            }
            deal_damage(game, cx.source_id(), Target::Obj(o), damage, false);
        }
        _ => {}
    }
    Some(())
}
