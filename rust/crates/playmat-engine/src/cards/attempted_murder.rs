//! Attempted Murder: "Choose target creature. Roll X six-sided dice. For each even result, put two -1/-1 counters on
//! that creature. For each odd result, create a 1/2 blue Bird creature token with flying named Storm Crow."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AttemptedMurder.AttemptedMurderEffect", apply).tokens(&["StormCrowToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let mut evens = 0i32;
    let mut odds = 0i32;
    for _ in 0..x {
        let r = roll_die(game, you, 6, src);
        if r > 0 {
            if r % 2 == 0 {
                evens += 1;
            } else {
                odds += 1;
            }
        }
    }
    if evens > 0 {
        if let Some(p) = cx.obj(0) {
            if game.obj(p).zone == Zone::Battlefield {
                add_counters_by(game, p, "-1/-1", 2 * evens, Some(you));
            }
        }
    }
    if odds > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, odds);
        }
    }
    Some(())
}
