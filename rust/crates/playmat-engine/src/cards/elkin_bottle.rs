//! Elkin Bottle: "{3}, {T}, Exile the top card of your library. Until the beginning of your next upkeep, you may play
//! that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElkinBottle.ElkinBottleExileEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(card) = game.player(controller).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        // No player gets priority in the untap step, so "until the beginning of your next upkeep" ends after the
        // turn immediately preceding your next turn.
        let seats = game.seats() as u32;
        let last_turn = match game.active {
            Some(active) if active == controller => game.turn + seats.saturating_sub(1),
            Some(active) => {
                let offset = ((controller as u32 + seats - active as u32) % seats).max(1);
                game.turn + offset - 1
            }
            None => game.turn,
        };
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((controller, last_turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = false;
    }
    Some(())
}
