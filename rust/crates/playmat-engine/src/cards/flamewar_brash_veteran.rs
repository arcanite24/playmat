//! Flamewar, Brash Veteran: "{1}, Discard your hand: Put all exiled cards you own with intel counters on them into
//! your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FlamewarBrashVeteran.FlamewarBrashVeteranEffect", apply),
    Handler::effect("FlamewarBrashVeteran.FlamewarStreetwiseOperativeEffect", exile_with_intel),
];

/// Exiles X cards from the top of your library face down and puts an intel counter on each, where X is the damage.
fn exile_with_intel(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let damage = cx.item.x.max(0) as usize;
    if damage == 0 {
        return Some(());
    }
    let top: Vec<ObjId> = game.player(you).library.iter().copied().take(damage).collect();
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).face_down = true;
            game.obj_mut(card).exiled_face_down = true;
            game.obj_mut(card).add_counters("intel", 1);
        }
    }
    Some(())
}

/// Moves all exiled cards owned by the controller with intel counters on them into the controller's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).owner == controller && game.obj(c).counter("intel") > 0)
        .collect();
    for c in cards {
        let o = game.obj_mut(c);
        o.face_down = false;
        o.exiled_face_down = false;
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
