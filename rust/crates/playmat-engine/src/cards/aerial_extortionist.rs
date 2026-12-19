//! Aerial Extortionist: "Whenever Aerial Extortionist enters the battlefield or deals combat damage to a player,
//! exile up to one target nonland permanent. For as long as that card remains exiled, its owner may cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AerialExtortionist.AerialExtortionistExileEffect", apply)];

/// Exiles the targeted nonland permanent; while that card remains in exile, its owner may cast it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(target).owner;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        let o = game.obj_mut(target);
        o.may_play = Some((owner, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = true;
    }
    Some(())
}
