//! Body Double: "You may have Body Double enter the battlefield as a copy of any creature card in a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BodyDouble.BodyDoubleCopyEffect", apply)];

/// Optionally has Body Double enter as a copy of any creature card in any graveyard (not targeting).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let possible: Vec<ObjId> = game
        .players
        .iter()
        .flat_map(|p| p.graveyard.iter().copied())
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, "")?;
    let Some(&copy_from) = chosen.first() else { return Some(()) };
    let copy = game.obj(copy_from).copiable();
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
