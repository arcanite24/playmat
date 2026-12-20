//! Bottled Cloister: "At the beginning of each opponent's upkeep, exile all cards from your hand face down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BottledCloister.BottledCloisterExileEffect", apply)];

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
