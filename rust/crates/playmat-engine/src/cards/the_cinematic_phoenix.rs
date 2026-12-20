//! The Cinematic Phoenix: "Tap six untapped creatures you control: Return The Cinematic Phoenix from your graveyard to
//! the battlefield. If you tapped six legendary creatures this way, you win the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheCinematicPhoenix.TheCinematicPhoenixEffect", apply)];

/// Wins the game if every creature tapped to pay the activation cost is legendary.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let tapped = &cx.item.tapped_for_cost;
    if tapped.is_empty() {
        return Some(());
    }
    if tapped.iter().all(|&id| game.has_supertype(id, "LEGENDARY")) {
        win_game(game, cx.controller());
    }
    Some(())
}
