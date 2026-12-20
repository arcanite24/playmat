//! Spymaster's Vault: "{B}, {T}: Target creature you control connives X, where X is the number of creatures that died
//! this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpymastersVault.SpymastersVaultEffect", apply)];

/// Target creature connives X, where X is the number of creatures that died this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let deaths = game.watch.died.len() as i32;
    if deaths < 1 {
        return Some(());
    }
    let Some(target) = cx.obj(0) else { return Some(()) };
    let p = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    if connive_replaced(game, target, p) {
        return Some(());
    }
    draw(game, p, deaths as usize);
    let gone = discard(game, d, p, deaths);
    if d.stopped() {
        return None;
    }
    let n = gone.iter().filter(|c| !game.has_type(**c, CardType::Land)).count() as i32;
    if n > 0 && game.obj(target).zone == Zone::Battlefield && game.obj(target).zcc == zcc {
        put_counters(game, target, "+1/+1", n, p);
    }
    Some(())
}
