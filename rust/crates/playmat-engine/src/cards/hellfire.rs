//! Hellfire: "Destroy all nonblack creatures. Hellfire deals X plus 3 damage to you, where X is the number of
//! creatures that died this way."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("Hellfire.HellfireEffect", apply)];

/// Destroys all active nonblack creatures, counts those that went to the graveyard, and deals that many plus 3
/// damage to the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out && game.has_type(p, CardType::Creature) && !game.colors(p).contains(&Color::B)
        })
        .collect();
    let mut died = 0i32;
    for creature in targets {
        if game.obj(creature).zone == Zone::Battlefield {
            destroy(game, creature);
            if game.obj(creature).zone == Zone::Graveyard {
                died += 1;
            }
        }
    }
    deal_damage(game, cx.source_id(), Target::Player(you), died + 3, false);
    Some(())
}
