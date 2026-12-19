//! Righteous Fury: "Destroy all tapped creatures. You gain 2 life for each creature destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RighteousFury.RighteousFuryEffect", apply)];

/// Destroys all tapped creatures on the battlefield and gains 2 life for each creature actually destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.obj(o).tapped)
        .collect();
    let mut destroyed = 0;
    for creature in creatures {
        let zcc = game.obj(creature).zcc;
        destroy(game, creature);
        if !(game.obj(creature).zone == Zone::Battlefield && game.obj(creature).zcc == zcc) {
            destroyed += 1;
        }
    }
    if destroyed > 0 {
        gain_life(game, cx.controller(), destroyed * 2);
    }
    Some(())
}
