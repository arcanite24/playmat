//! The Warring Triad: "{T}, Mill a card: Target player adds one mana of any color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheWarringTriad.TheWarringTriadEffect", apply)];

/// Target player chooses a color and adds one mana of that color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let color = any_color_owed(game, d, player, None, "Choose color")?;
    game.player_mut(player).mana_pool.colored[color.index()] += 1;
    Some(())
}
