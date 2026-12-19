//! Spoils of Evil: "For each artifact or creature card in target opponent's graveyard, add {C} and you gain 1 life."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpoilsOfEvil.SpoilsOfEvilEffect", apply)];

/// Gains 1 life and adds {C} for each artifact or creature card in the targeted opponent's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let count = game
        .player(opp)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Artifact) || game.has_type(c, CardType::Creature))
        .count() as i32;
    gain_life(game, you, count);
    if count > 0 {
        game.player_mut(you).add_pool_mana(Mana { colorless: count as u32, ..Mana::default() }, false, false);
    }
    Some(())
}
