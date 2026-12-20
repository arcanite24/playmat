//! Anowon, the Ruin Thief: "Other Rogues you control get +1/+1. Whenever one or more Rogues you control deal combat
//! damage to a player, that player mills a card for each 1 damage dealt to them. If the player mills at least one
//! creature card this way, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnowonTheRuinThief.AnowonTheRuinThiefEffect", apply)];

/// Mills cards equal to the saved batch damage from the damaged player; if any milled card is a creature, draws one
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let damage = cx.item.x.max(0) as usize;
    let top: Vec<ObjId> = game.player(p).library.iter().take(damage).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
    }
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    if top.iter().any(|c| game.obj(*c).is(CardType::Creature)) {
        draw(game, cx.controller(), 1);
    }
    Some(())
}
