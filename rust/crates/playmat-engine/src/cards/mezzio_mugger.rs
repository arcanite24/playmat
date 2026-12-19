//! Mezzio Mugger: "Whenever Mezzio Mugger attacks, exile the top card of each player's library. You may play those
//! cards this turn, and you may spend mana as though it were mana of any color to cast those spells. Blitz {2}{R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MezzioMugger.MezzioMuggerEffect", apply)];

/// Exiles the top card of each living player's library and makes those cards playable by the controller this turn,
/// allowing mana of any type to be spent to cast them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut tops = Vec::new();
    // MezzioMugger.java:70 calls game.getOpponents(source.getControllerId(), true), skipping the controller.
    for i in 1..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(&top) = game.player(p).library.first() {
            tops.push(top);
        }
    }
    if tops.is_empty() {
        return Some(());
    }
    let turn = game.turn;
    for c in tops {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
        }
    }
    Some(())
}
