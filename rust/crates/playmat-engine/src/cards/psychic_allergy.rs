//! Psychic Allergy: "At the beginning of each opponent's upkeep, Psychic Allergy deals X damage to that player, where
//! X is the number of nontoken permanents of the chosen color they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PsychicAllergy.PsychicAllergyEffect", apply)];

/// Deals damage equal to the number of nontoken permanents of the chosen color that player controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let src = cx.source_id();
    let Some(color) = super::hall_of_triumph::chosen_color(game, src) else {
        return Some(());
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.controller == player && !o.token && !o.phased_out && game.colors(id).contains(&color)
        })
        .count() as i32;
    if count > 0 {
        deal_damage(game, src, Target::Player(player), count, false);
    }
    Some(())
}
