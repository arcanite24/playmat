//! Mad Science Fair Project: "{T}: Roll a six-sided die. On a 3 or lower, target player adds {C}. Otherwise, that
//! player adds one mana of any color they choose."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MadScienceFairProject.MadScienceFairProjectEffect", apply)];

/// Rolls a d6; on 3 or lower target player adds {C}, otherwise they choose a color and add one mana of that color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let roll = roll_die(game, you, 6, cx.source_id());
    if roll <= 3 {
        game.player_mut(target).mana_pool.colorless += 1;
    } else {
        let color = any_color_owed(game, d, target, None, "Choose color")?;
        game.player_mut(target).mana_pool.colored[color.index()] += 1;
    }
    Some(())
}
