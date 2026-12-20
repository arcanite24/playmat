//! Mindleecher: "Mutate {4}{B}. Flying. Whenever this creature mutates, exile the top card of each opponent's library
//! face down. You may look at and play those cards for as long as they remain exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mindleecher.MindleecherEffect", apply)];

/// Exiles the top card of each opponent's library face down; you may look at and play those cards for as long as
/// they remain exiled.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    for k in 1..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(c) = game.player(p).library.first().copied() {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.may_play = Some((you, u32::MAX));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = false;
            o.cast_only = false;
            o.exiled_face_down = true;
        }
    }
    Some(())
}
