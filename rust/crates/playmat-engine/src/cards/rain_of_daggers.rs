//! Rain of Daggers: "Destroy all creatures target opponent controls. You lose 2 life for each creature destroyed this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RainOfDaggers.RainOfDaggersEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
        .map(|p| (p, game.obj(p).zcc))
        .collect();
    let mut destroyed = 0;
    for (c, zcc) in creatures {
        if game.obj(c).zone == Zone::Battlefield && game.obj(c).zcc == zcc {
            destroy(game, c);
            if game.obj(c).zone != Zone::Battlefield || game.obj(c).zcc != zcc {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 {
        lose_life_by(game, cx.controller(), destroyed * 2, Some(cx.source_id()), false);
    }
    Some(())
}
