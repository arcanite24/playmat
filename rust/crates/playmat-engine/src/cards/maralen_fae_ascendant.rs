//! Maralen, Fae Ascendant: "Whenever Maralen or another Elf or Faerie you control enters, exile the top two cards
//! of target opponent's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MaralenFaeAscendant.MaralenFaeAscendantEffect", apply)];

/// Exiles the top two cards of target opponent's library into this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let top: Vec<ObjId> = game.player(opp).library.iter().copied().take(2).collect();
    if top.is_empty() {
        return Some(());
    }
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some(cx.source);
        }
    }
    Some(())
}
