//! Altar of Shadows: "At the beginning of your precombat main phase, add {B} for each charge counter on Altar of
//! Shadows."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AltarOfShadows.AltarOfShadowsEffect", apply)];

/// While the source is still on the battlefield (and phased in), add one {B} per charge counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || game.obj(src).phased_out {
        return Some(());
    }
    let charge = game.obj(src).counter("charge");
    if charge > 0 {
        let snow = game.is_snow(src);
        game.player_mut(cx.controller()).add_pool_mana(Mana::of(Color::B, charge as u32), snow, false);
    }
    Some(())
}
