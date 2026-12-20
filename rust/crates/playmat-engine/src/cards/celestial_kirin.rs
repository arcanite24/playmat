//! Celestial Kirin: "Whenever you cast a Spirit or Arcane spell, destroy all permanents with that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CelestialKirin.CelestialKirinEffect", apply)];

/// Destroys all permanents whose mana value equals the triggering spell's mana value (captured on the trigger item).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.cast_spell.is_none() && cx.obj(0).is_none() {
        return Some(());
    }
    let cmc = cx.item.x;
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).def.mana_value() as i32 == cmc)
        .collect();
    for p in to_destroy {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
