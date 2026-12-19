//! Jester's Scepter: "When Jester's Scepter enters, exile the top five cards of target player's library face down.
//! You may look at those cards for as long as they remain exiled. {2}, {T}, Put a card exiled with Jester's Scepter
//! into its owner's graveyard: Counter target spell if it has the same name as that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JestersScepter.JestersScepterEffect", apply)];

/// Exiles the top five cards of the targeted player's library face down into this source's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let top: Vec<ObjId> = game.player(player).library.iter().take(5).copied().collect();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some(cx.source);
            o.exiled_face_down = true;
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
        }
    }
    Some(())
}
