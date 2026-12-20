//! Samite Censer-Bearer: "{W}, Sacrifice this creature: Prevent the next 1 damage that would be dealt to each
//! creature you control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SamiteCenserBearer.SamiteCenserBearerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Creature))
        .map(|p| (p, game.obj(p).zcc))
        .collect();
    for (p, zcc) in creatures {
        game.prevent_to_target.push((Target::Obj(p), zcc, 1, false, src));
    }
    Some(())
}
