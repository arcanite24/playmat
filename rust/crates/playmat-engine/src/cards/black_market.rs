//! Black Market: "Whenever a creature dies, put a charge counter on Black Market. At the beginning of your first
//! main phase, add {B} for each charge counter on Black Market."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlackMarket.BlackMarketEffect", apply)];

/// Adds {B} to the controller's mana pool for each charge counter on this permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let n = game.obj(cx.source_id()).counter("charge");
    if n > 0 {
        game.player_mut(cx.controller()).mana_pool.colored[Color::B.index()] += n as u32;
    }
    Some(())
}
