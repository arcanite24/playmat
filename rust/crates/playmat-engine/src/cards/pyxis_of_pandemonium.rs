//! Pyxis of Pandemonium:
//! - "{T}: Each player exiles the top card of their library face down."
//! - "{7}, {T}, Sacrifice Pyxis of Pandemonium: Each player turns face up all cards they own exiled with Pyxis of
//!   Pandemonium, then puts all permanent cards among them onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PyxisOfPandemonium.PyxisOfPandemoniumExileEffect", exile_top),
    Handler::effect("PyxisOfPandemonium.PyxisOfPandemoniumPutOntoBattlefieldEffect", put_onto_battlefield),
];

/// Each player exiles the top card of their library face down, linked to this permanent instance in `exiled_for_source`.
fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let Some(top) = game.player(p).library.first().copied() else {
            continue;
        };
        game.move_to(top, Zone::Exile);
        if game.obj(top).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, top));
            let o = game.obj_mut(top);
            o.face_down = true;
            o.exiled_face_down = true;
        }
    }
    Some(())
}

/// Turns face up all cards exiled with this permanent instance (using LKI `cx.source` after sacrifice) and puts all
/// permanent cards among them onto the battlefield simultaneously under their owners' control.
fn put_onto_battlefield(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let mut exiled: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|&&(s, z, c)| s == src && z == zcc && game.obj(c).zone == Zone::Exile)
        .map(|&(_, _, c)| c)
        .collect();
    exiled.dedup();
    if exiled.is_empty() {
        return Some(());
    }
    let mut permanents = Vec::new();
    for c in exiled {
        let o = game.obj_mut(c);
        o.face_down = false;
        o.exiled_face_down = false;
        if o.def.is_permanent_card() {
            permanents.push(c);
        }
    }
    if permanents.is_empty() {
        return Some(());
    }
    game.entering_together = permanents.clone();
    let mut stopped = false;
    for c in permanents {
        let owner = game.obj(c).owner;
        enter_battlefield(game, d, c, owner, false);
        if d.stopped() {
            stopped = true;
            break;
        }
    }
    game.entering_together.clear();
    if stopped {
        return None;
    }
    Some(())
}
