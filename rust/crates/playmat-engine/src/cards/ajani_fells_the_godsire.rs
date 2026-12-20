//! Ajani Fells the Godsire: Chapter II "Create a 2/1 white Cat Warrior creature token, then put a vigilance counter
//! on a creature you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AjaniFellsTheGodsire.AjaniFellsTheGodsireCounterEffect", apply)];

/// Chooses a creature you control (non-targeting) and puts a vigilance counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, "to give a vigilance counter")?;
    if let Some(&p) = chosen.first() {
        if game.obj(p).zone == Zone::Battlefield {
            add_counters_by(game, p, "vigilance", 1, Some(you));
        }
    }
    Some(())
}
