//! Chaotic Backlash: "Chaotic Backlash deals damage to target player equal to twice the number of white and/or blue
//! permanents they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChaoticBacklash.ChaoticBacklashEffect", apply)];

/// Counts the target player's white and/or blue permanents (counting multicolor white-blue permanents once) and deals
/// twice that much damage to that player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.obj(*o).controller == target && !game.obj(*o).phased_out && {
                let colors = game.colors(*o);
                colors.contains(&Color::W) || colors.contains(&Color::U)
            }
        })
        .count() as i32;
    let amount = 2 * count;
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Player(target), amount, false);
    }
    Some(())
}
