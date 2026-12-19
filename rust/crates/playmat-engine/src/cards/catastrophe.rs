//! Catastrophe: "Destroy all lands or all creatures. Creatures destroyed this way can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Catastrophe.CatastropheEffect", apply)];

/// Asks whether to destroy all lands or all creatures; any creature destroyed this way can't be regenerated.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let destroy_lands = choose_use(
        game,
        d,
        cx.controller(),
        "Destroy all lands? (otherwise all creatures are destroyed)",
    )?;
    if destroy_lands {
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Land))
            .collect();
        for p in lands {
            let regenerates = !game.has_type(p, CardType::Creature);
            destroy_with(game, p, regenerates);
        }
    } else {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
            .collect();
        for p in creatures {
            destroy_with(game, p, false);
        }
    }
    Some(())
}
