//! Wall of Mourning: "Defender. When Wall of Mourning enters, exile a card from the top of your library face down
//! for each opponent you have. Coven - At the beginning of your end step, if you control three or more creatures with
//! different powers, put a card exiled with Wall of Mourning into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WallOfMourning.WallOfMourningExileEffect", exile_top),
    Handler::effect("WallOfMourning.WallOfMourningReturnEffect", return_random),
];

/// Exiles the top card of the controller's library face down for each living opponent into this permanent's exile
/// zone.
fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).count();
    if opps == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().take(opps).copied().collect();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.face_down = true;
            o.exiled_face_down = true;
            o.exiled_with = Some(cx.source);
        }
    }
    Some(())
}

/// Puts a random card exiled with this permanent into its owner's hand.
fn return_random(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some(cx.source))
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let idx = if exiled.len() > 1 { game.rng.next_int_bound(exiled.len() as i32) as usize } else { 0 };
    let card = exiled[idx];
    let o = game.obj_mut(card);
    o.face_down = false;
    o.exiled_face_down = false;
    game.move_to(card, Zone::Hand);
    Some(())
}
