//! Crime // Punishment (Punishment): "Destroy each artifact, creature, and enchantment with mana value X."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrimePunishment.PunishmentEffect", apply)];

/// Destroys every phased-in artifact, creature, and enchantment on the battlefield whose mana value equals X.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && o.def.mana_value() as i32 == x
                && (game.has_type(id, CardType::Artifact)
                    || game.has_type(id, CardType::Creature)
                    || game.has_type(id, CardType::Enchantment))
        })
        .collect();
    for id in to_destroy {
        destroy(game, id);
    }
    Some(())
}
