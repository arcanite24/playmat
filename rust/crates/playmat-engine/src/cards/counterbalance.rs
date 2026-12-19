//! Counterbalance: "Whenever an opponent casts a spell, you may reveal the top card of your library. If you do,
//! counter that spell if it has the same mana value as the revealed card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Counterbalance.CounterbalanceEffect", apply)];

/// Reveals the top card of the controller's library and counters the triggering spell if its mana value matches.
/// The optional "you may" prompt is handled by the trigger definition before this effect runs.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let Some(spell_x) = game.stack.iter().find(|i| i.card == spell && i.ability.is_none()).map(|i| i.x) else {
        return Some(());
    };
    let Some(top) = game.player(controller).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    let top_mv = game.obj(top).def.mana_value() as i32;
    let spell_def = &game.obj(spell).def;
    let spell_mv = spell_def.mana_value() as i32 + spell_x * spell_def.cost.x as i32;
    if top_mv == spell_mv && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), controller);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
