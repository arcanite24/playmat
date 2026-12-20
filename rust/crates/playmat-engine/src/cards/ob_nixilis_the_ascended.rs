//! Ob Nixilis, the Ascended: "When Ob Nixilis enters, destroy all tapped creatures your opponents control. You gain 1
//! life for each creature destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ObNixilisTheAscended.ObNixilisTheAscendedEffect", apply)];

/// Destroys all tapped creatures controlled by opponents, then gains 1 life for each creature actually destroyed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = game.opponents_of(you);
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.tapped && opps.contains(&o.controller) && game.has_type(id, CardType::Creature)
        })
        .collect();
    let mut destroyed = 0i32;
    for id in targets {
        if game.obj(id).zone == Zone::Battlefield {
            destroy_with(game, id, true);
            if game.obj(id).zone != Zone::Battlefield {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 {
        gain_life(game, you, destroyed);
    }
    Some(())
}
