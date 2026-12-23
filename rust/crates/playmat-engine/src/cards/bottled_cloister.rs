//! Bottled Cloister: "At the beginning of each opponent's upkeep, exile all cards from your hand face down."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BottledCloister.BottledCloisterExileEffect", apply),
    Handler::effect("BottledCloister.BottledCloisterReturnEffect", return_exiled),
];

/// Returns all cards you own exiled with Bottled Cloister to your hand, then draws a card.
fn return_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let cards: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|&&(s, z, c)| {
            s == src && z == zcc && game.obj(c).zone == Zone::Exile && game.obj(c).owner == you
        })
        .map(|&(_, _, c)| c)
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    dredge_or_draw(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}

/// Exiles all cards from the controller's hand face down into Bottled Cloister's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).hand.clone();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.exiled_face_down = true;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}
