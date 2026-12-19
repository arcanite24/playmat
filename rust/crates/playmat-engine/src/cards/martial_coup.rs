//! Martial Coup: "Create X 1/1 white Soldier creature tokens. If X is 5 or more, destroy all other creatures."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MartialCoup.MartialCoupEffect", apply).tokens(&["SoldierToken"])];

/// Creates X 1/1 white Soldier tokens; if X is 5 or more, destroys all other active creatures (regeneration allowed).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let amount = cx.item.x;
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    if amount > 0 {
        cx.create_tokens(game, d, token, amount);
        if d.stopped() {
            return None;
        }
    }
    if amount > 4 {
        let created: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == cx.controller())
            .collect();
        let to_destroy: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature) && !created.contains(&id))
            .collect();
        for id in to_destroy {
            if game.obj(id).zone == Zone::Battlefield {
                destroy_with(game, id, true);
            }
        }
    }
    Some(())
}
