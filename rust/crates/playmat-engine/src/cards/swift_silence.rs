//! Swift Silence: "Counter all other spells. Draw a card for each spell countered this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwiftSilence.SwiftSilenceEffect", apply)];

/// Counters every other spell on the stack and draws a card for each spell actually countered.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let to_counter: Vec<ObjId> = game
        .stack
        .iter()
        .rev()
        .filter(|item| item.ability.is_none() && item.delayed.is_none() && item.card != src)
        .map(|item| item.card)
        .collect();
    let mut countered = 0usize;
    for card in to_counter {
        if let Some(pos) = game
            .stack
            .iter()
            .rposition(|item| item.ability.is_none() && item.delayed.is_none() && item.card == card)
        {
            if game.obj(card).zone == Zone::Stack && !cant_be_countered(game, card) {
                note_countered(game, card, src, you);
                Arc::make_mut(&mut game.stack).remove(pos);
                game.move_to(card, Zone::Graveyard);
                countered += 1;
            }
        }
    }
    if countered > 0 {
        dredge_or_draw(game, d, you, countered);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
