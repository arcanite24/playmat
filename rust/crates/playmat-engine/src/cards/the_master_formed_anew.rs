//! The Master, Formed Anew: "Body Thief -- When you cast this spell, you may exile a creature you control and put a
//! takeover counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheMasterFormedAnew.TheMasterFormedAnewExileEffect", apply),
    Handler::effect("TheMasterFormedAnew.TheMasterFormedAnewCopyEffect", copy_exiled),
];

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

/// Optional as-enters copy of a creature card in exile with a takeover counter on it.
fn copy_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let cands: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature) && game.obj(c).counter("takeover") > 0)
        .collect();
    if cands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cands, &cands, 0, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let def = game.obj(card).def.clone();
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.def = def;
    Some(())
}
