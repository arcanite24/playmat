//! Ringwraiths: "When Ringwraiths enters, target creature an opponent controls gets -3/-3 until end of turn. If that
//! creature is legendary, its controller loses 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Ringwraiths.RingwraithsEffect", apply)];

/// If the targeted creature is still on the battlefield and legendary, its controller loses 3 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone == Zone::Battlefield && game.has_supertype(perm, "LEGENDARY") {
        let controller = game.obj(perm).controller;
        lose_life(game, controller, 3);
    }
    Some(())
}
