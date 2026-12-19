//! The Master, Formed Anew: "Body Thief -- When you cast this spell, you may exile a creature you control and put a
//! takeover counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheMasterFormedAnew.TheMasterFormedAnewExileEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_type(*id, CardType::Creature))
        .collect();
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, 1, &item_rule(game, cx.item))?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile && !game.obj(perm).token {
        game.obj_mut(perm).add_counters("takeover", 1);
    }
    Some(())
}
