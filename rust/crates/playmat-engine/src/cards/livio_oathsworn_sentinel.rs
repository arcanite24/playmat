//! Livio, Oathsworn Sentinel: "{1}{W}: Choose another target creature. Its controller may exile it with an aegis counter
//! on it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LivioOathswornSentinel.LivioOathswornSentinelExileEffect", apply)];

/// Asks the target creature's controller if they want to exile it; if so, exiles it and puts an aegis counter on the
/// exiled card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(perm).controller;
    let msg = format!("Exile {} with an aegis counter on it?", game.obj(perm).def.name);
    if !choose_use(game, d, ctrl, &msg)? {
        return Some(());
    }
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile && !game.obj(perm).token {
        put_counters(game, perm, "aegis", 1, cx.controller());
    }
    Some(())
}
