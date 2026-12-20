//! Boros Strike-Captain: "Battalion - Whenever Boros Strike-Captain and at least two other creatures attack, exile
//! the top card of your library. During any turn you attacked with three or more creatures, you may play that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BorosStrikeCaptain.BorosStrikeCaptainEffect", apply)];

/// Exiles the top card of your library and makes it playable during any turn you attacked with three or more creatures.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let card = *game.player(you).library.first()?;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let o = game.obj_mut(card);
    o.may_play = Some((you, u32::MAX));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.may_play_if = Some(attacked_with_three_or_more);
    Some(())
}

/// Matches `BorosStrikeCaptainWatcher.checkPlayer`: three or more attackers declared by `seat` this turn.
fn attacked_with_three_or_more(game: &Game, seat: Seat) -> bool {
    game.player(seat).attackers_this_turn >= 3
}
