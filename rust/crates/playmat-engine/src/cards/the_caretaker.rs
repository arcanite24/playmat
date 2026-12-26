//! The Caretaker: "At the beginning of each end step, if you faced a dilemma this turn, target opponent exiles cards
//! from the top of their library until they exile a nonland card. You may cast that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheCaretaker.TheCaretakerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut found = None;
    while let Some(card) = game.player(opp).library.first().copied() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let is_land = game.obj(card).def.is(CardType::Land);
            if !is_land {
                found = Some(card);
                break;
            }
        } else {
            break;
        }
    }
    if let Some(card) = found {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((you, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.any_mana = true;
    }
    Some(())
}
