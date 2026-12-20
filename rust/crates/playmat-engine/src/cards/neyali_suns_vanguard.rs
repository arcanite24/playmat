//! Neyali, Suns' Vanguard: "Attacking tokens you control have double strike. Whenever one or more tokens you control
//! attack a player, exile the top card of your library. During any turn you attacked with a token, you may play that
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NeyaliSunsVanguard.NeyaliSunsVanguardEffect", apply)];

/// Whether `seat` attacked with a token this turn (matching XMage's NeyaliSunsVanguardWatcher).
fn token_attacked_this_turn(game: &Game, seat: Seat) -> bool {
    game.attacked_this_turn.iter().any(|(id, zcc)| {
        let o = game.obj(*id);
        o.token && if o.zcc == *zcc { o.controller == seat } else { o.owner == seat }
    })
}

/// Exiles the top card of the controller's library and makes it playable during any turn the controller attacked with
/// a token.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.exiled_for_source.push((cx.source_id(), cx.source.1, card));
    let o = game.obj_mut(card);
    o.may_play = Some((you, u32::MAX));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.may_play_if = Some(token_attacked_this_turn);
    o.cast_only = false;
    o.any_mana = false;
    Some(())
}
