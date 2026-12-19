//! Citadel of Pain: "At the beginning of each player's end step, Citadel of Pain deals X damage to that player,
//! where X is the number of untapped lands they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CitadelOfPain.CitadelOfPainEffect", apply)];

/// Deals damage to the active player equal to the number of untapped lands they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else { return Some(()) };
    let damage = game
        .battlefield
        .iter()
        .filter(|p| {
            let o = game.obj(**p);
            o.controller == active && !o.tapped && game.has_type(**p, CardType::Land)
        })
        .count() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(active), damage, false);
    }
    Some(())
}
