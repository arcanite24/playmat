//! Szat's Will: "Choose one. If you control a commander as you cast this spell, you may choose both.
//! - Each opponent sacrifices a creature they control with the greatest power.
//! - Exile all opponents' graveyards, then create X 0/1 black Thrull creature tokens, where X is the greatest power
//!   among creature cards exiled this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SzatsWill.SzatsWillEffect", apply).tokens(&["BreedingPitThrullToken"])];

/// Exiles all cards from all opponents' graveyards, then creates Thrull tokens equal to the greatest power among
/// creature cards exiled this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(you) {
        if game.player(opp).lost {
            continue;
        }
        cards.extend(game.player(opp).graveyard.iter().copied());
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let max_power = cards
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile && game.has_type(c, CardType::Creature))
        .map(|c| game.obj(c).def.power)
        .max()
        .unwrap_or(0);
    if max_power > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], max_power);
    }
    Some(())
}
