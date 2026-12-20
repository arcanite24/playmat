//! Hypnox: "When Hypnox enters, if you cast it from your hand, exile all cards from target opponent's hand. When
//! Hypnox leaves the battlefield, return the exiled cards to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Hypnox.HypnoxExileEffect", apply)];

/// Exiles all cards from target opponent's hand face up into this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(target).hand.clone();
    for c in hand {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.exiled_face_down = false;
            o.face_down = false;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}
