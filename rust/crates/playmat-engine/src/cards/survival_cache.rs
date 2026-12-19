//! Survival Cache: "You gain 2 life. Then if you have more life than an opponent, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurvivalCache.SurvivalCacheEffect", apply)];

/// Draws a card if the controller has strictly more life than at least one living opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let my_life = game.player(you).life;
    let more_life = (1..game.seats())
        .map(|k| (you + k) % game.seats())
        .any(|p| !game.player(p).lost && game.player(p).life < my_life);
    if more_life {
        draw(game, you, 1);
    }
    Some(())
}
