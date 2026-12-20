//! Minamo's Meddling: "Counter target spell. That spell's controller reveals their hand, then discards each card
//! with the same name as a card spliced onto that spell."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MinamosMeddling.MinamosMeddlingCounterTargetEffect", apply)];

/// Counters target spell, then has its controller reveal their hand and discard each card matching the name of a
/// card spliced onto that spell.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    for target_id in cx.objs(0) {
        let Some(stack_idx) = game
            .stack
            .iter()
            .rposition(|i| i.card == target_id && i.ability.is_none() && i.delayed.is_none())
        else {
            continue;
        };
        let spell_controller = game.stack[stack_idx].controller;
        let spliced_names: Vec<String> = game.stack[stack_idx]
            .spliced
            .iter()
            .map(|(c, _, _)| game.obj(*c).name().to_string())
            .collect();
        if !cant_be_countered(game, target_id) {
            note_countered(game, target_id, src, you);
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != target_id || i.ability.is_some() || i.delayed.is_some());
            game.move_to(target_id, Zone::Graveyard);
        }
        if game.player(spell_controller).lost {
            continue;
        }
        let hand = game.player(spell_controller).hand.clone();
        if !hand.is_empty() {
            let cards = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
            game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
        }
        let to_discard: Vec<ObjId> = hand
            .into_iter()
            .filter(|&c| spliced_names.iter().any(|n| n == game.obj(c).name()))
            .collect();
        if !to_discard.is_empty() {
            for c in to_discard {
                discard_card(game, spell_controller, c);
            }
            game.discarded_cards();
        }
    }
    Some(())
}
