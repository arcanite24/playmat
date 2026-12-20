//! Wurmquake: "Corrupted - Create an X/X green Phyrexian Wurm creature token with trample and toxic 1, where X is
//! the amount of mana spent to cast this spell. Then for each opponent with three or more poison counters, you create
//! another one of those tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Wurmquake.WurmquakeEffect", apply).tokens(&["PhyrexianWurmToken"])];

/// Creates an X/X Phyrexian Wurm token (X = mana spent to cast this spell), then one more for each living opponent
/// with three or more poison counters.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let x = game.obj(cx.source_id()).mana_spent as i32;
    let mut token = base.clone();
    token.power = x;
    token.toughness = x;
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    let amount = game.opponents_of(cx.controller()).into_iter().filter(|&p| poison(game, p) >= 3).count() as i32;
    if amount > 0 {
        cx.create_tokens(game, d, &token, amount);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
