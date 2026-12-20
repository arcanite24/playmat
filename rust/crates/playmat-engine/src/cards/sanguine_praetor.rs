//! Sanguine Praetor: "{B}, Sacrifice a creature: Destroy each creature with the same mana value as the sacrificed
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SanguinePraetor.SanguinePraetorEffect", apply)];

/// Destroys every creature on the battlefield whose mana value equals that of the sacrificed creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cmc = if cx.item.sacrificed.is_empty() { 0 } else { cx.item.sacrificed_stats[2] };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Creature) && game.obj(p).def.mana_value() as i32 == cmc)
        .collect();
    for p in creatures {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
