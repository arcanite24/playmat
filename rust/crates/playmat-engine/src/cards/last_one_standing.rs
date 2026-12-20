//! Last One Standing: "Choose a creature at random, then destroy the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LastOneStanding.LastOneStandingEffect", apply)];

/// With two or more active creatures on the battlefield, picks one at random to spare and destroys the rest.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    if creatures.len() < 2 {
        return Some(());
    }
    let to_save = creatures[game.rng.next_int_bound(creatures.len() as i32) as usize];
    for p in creatures {
        if p != to_save {
            destroy(game, p);
        }
    }
    Some(())
}
