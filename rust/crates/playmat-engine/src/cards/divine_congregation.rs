//! Divine Congregation: "You gain 2 life for each creature target player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DivineCongregation.DivineCongregationEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let o = game.obj(*id);
            o.controller == player && !o.phased_out && game.has_type(*id, CardType::Creature)
        })
        .count();
    gain_life(game, cx.controller(), 2 * count as i32);
    Some(())
}
