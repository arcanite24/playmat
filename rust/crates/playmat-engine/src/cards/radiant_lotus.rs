//! Radiant Lotus: "{T}, Sacrifice one or more artifacts: Choose a color. Target player adds three mana of the
//! chosen color for each artifact sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RadiantLotus.RadiantLotusEffect", apply)];

/// Chooses a color and adds three mana of that color to the targeted player for each artifact sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mana_count = cx.item.sacrificed.len().saturating_mul(3) as u32;
    let prompt = format!("Select a color of mana to add {mana_count} of it");
    let color = any_color_asking(game, d, cx.controller(), &crate::card::ManaCost::default(), &prompt)?;
    if let Some(target_player) = cx.player(0) {
        game.player_mut(target_player).mana_pool.colored[color.index()] += mana_count;
        game.player_mut(target_player).sync_pool_units();
    }
    Some(())
}
