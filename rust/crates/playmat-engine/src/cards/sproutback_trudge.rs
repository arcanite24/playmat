//! Sproutback Trudge: "This spell costs {X} less to cast, where X is the amount of life you gained this turn. Trample.
//! At the beginning of your end step, if you gained life this turn, you may cast Sproutback Trudge from your
//! graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SproutbackTrudge.SproutbackTrudgeEffect", apply)];

/// Casts Sproutback Trudge from the graveyard, paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let obj = game.obj(src);
    if obj.zone != Zone::Graveyard || obj.zcc != cx.source.1 {
        return Some(());
    }
    cast_allowed(game, d, cx.controller(), src);
    if d.stopped() {
        return None;
    }
    Some(())
}
