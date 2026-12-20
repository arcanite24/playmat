//! Divine Reckoning: "Each player chooses a creature they control. Destroy the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DivineReckoning.DivineReckoningEffect", apply)];

/// Each living player in turn order chooses a creature they control (if they control any), then destroys every other
/// active creature on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let rule = item_rule(game, cx.item);
        if let Some(&pick) = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?.first() {
            chosen.push(pick);
        }
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && !chosen.contains(&o))
        .collect();
    for o in to_destroy {
        destroy(game, o);
    }
    Some(())
}
