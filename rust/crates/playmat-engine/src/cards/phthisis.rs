//! Phthisis: "Destroy target creature. Its controller loses life equal to its power plus its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Phthisis.PhthisisEffect", apply)];

/// Destroys the target creature and makes its controller lose life equal to its power plus its toughness (even if the
/// creature is indestructible or regenerates).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(creature).controller;
    let (power, toughness) = game.power_toughness(creature);
    let life_loss = power.saturating_add(toughness);
    destroy(game, creature);
    lose_life(game, controller, life_loss);
    Some(())
}
