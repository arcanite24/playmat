//! Hellion Eruption: "Sacrifice all creatures you control, then create that many 4/4 red Hellion creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("HellionEruption.HellionEruptionEffect", apply).tokens(&["HellionToken"])];

/// Sacrifices all active creatures you control, then creates that many 4/4 red Hellion creature tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    let count = creatures.len() as i32;
    for creature in creatures {
        if game.obj(creature).zone == Zone::Battlefield {
            sacrifice(game, creature);
        }
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, count);
    }
    Some(())
}
