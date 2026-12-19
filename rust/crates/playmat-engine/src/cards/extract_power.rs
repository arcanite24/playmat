//! Extract Power: "Look at the top card of each player's library, then exile those cards face down. You may play
//! them without paying their mana costs for as long as they remain exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExtractPower.ExtractPowerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let Some(&card) = game.player(seat).library.first() else { continue };
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, card));
            let o = game.obj_mut(card);
            o.may_play = Some((controller, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.play_free = true;
            o.any_mana = false;
            o.cast_only = false;
            o.exiled_face_down = true;
        }
    }
    Some(())
}
