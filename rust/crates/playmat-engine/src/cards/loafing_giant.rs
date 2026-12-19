//! Loafing Giant: "Whenever Loafing Giant attacks or blocks, mill a card. If a land card was milled this way, prevent
//! all combat damage Loafing Giant would deal this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LoafingGiant.LoafingGiantEffect", apply)];

/// Mills one card from the controller's library; if it is a land card, prevents all combat damage Loafing Giant would
/// deal this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else { return Some(()) };
    note(game, EventKind::Milled, Some(you), None, None, 1);
    game.move_to(top, Zone::Graveyard);
    if game.obj(top).is(CardType::Land) {
        let turn = game.turn;
        game.prevent_combat_from.retain(|(_, _, t)| *t == turn);
        game.prevent_combat_from.push((cx.source_id(), cx.source.1, turn));
    }
    Some(())
}
