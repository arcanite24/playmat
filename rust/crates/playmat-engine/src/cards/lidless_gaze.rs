//! Lidless Gaze: "Exile the top card of each player's library. Until the end of your next turn, you may play those
//! cards, and mana of any type can be spent to cast them. Flashback {2}{B}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LidlessGaze.LidlessGazeEffect", apply)];

/// Exiles the top card of each living player's library in turn order and lets the controller play those cards with
/// mana of any type until the end of their next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut exiled: Vec<ObjId> = Vec::new();
    for offset in 0..game.seats() {
        let seat = (you + offset) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        if let Some(&top) = game.player(seat).library.first() {
            game.move_to(top, Zone::Exile);
            exiled.push(top);
        }
    }
    let yours = game.active == Some(you);
    let until = if yours { game.turn + game.seats() as u32 } else { game.turn + 1 };
    for card in exiled {
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((you, until));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}
