//! Pernicious Deed: "{X}, Sacrifice Pernicious Deed: Destroy each artifact, creature, and enchantment with mana value
//! X or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PerniciousDeed.PerniciousDeedEffect", apply)];

/// Destroys every artifact, creature, and enchantment on the battlefield with mana value X or less.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            (game.has_type(p, CardType::Artifact)
                || game.has_type(p, CardType::Creature)
                || game.has_type(p, CardType::Enchantment))
                && (game.obj(p).def.mana_value() as i32) <= x
        })
        .collect();
    for p in targets {
        if game.obj(p).zone == Zone::Battlefield {
            destroy(game, p);
        }
    }
    Some(())
}
