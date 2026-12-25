//! Inscription of Abundance: "Target player gains X life, where X is the greatest power among creatures they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InscriptionOfAbundance.InscriptionOfAbundanceEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let max_power = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == player && game.has_type(id, CardType::Creature))
        .map(|id| game.power_toughness(id).0)
        .max()
        .unwrap_or(0);
    if max_power > 0 {
        gain_life(game, player, max_power);
    }
    Some(())
}
