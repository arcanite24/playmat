//! Syphon Flesh: "Each other player sacrifices a creature. You create a 2/2 black Zombie creature token for each
//! creature sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SyphonFlesh.SyphonFleshEffect", apply).tokens(&["ZombieToken"])];

/// Each other player in range order chooses a creature they control, then all chosen creatures are sacrificed and
/// the controller creates that many Zombie tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut chosen_all: Vec<ObjId> = Vec::new();
    for k in 1..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        chosen_all.extend(chosen);
    }
    let count = chosen_all.len() as i32;
    for perm in chosen_all {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    if count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
