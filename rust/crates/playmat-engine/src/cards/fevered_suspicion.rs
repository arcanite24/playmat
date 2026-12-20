//! Fevered Suspicion: "Each opponent exiles cards from the top of their library until they exile a nonland card. You
//! may cast any number of spells from among those nonland cards without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FeveredSuspicion.FeveredSuspicionEffect", apply)];

/// Exiles from the top of each opponent's library until a nonland card is hit, then lets the controller cast any number
/// of those exiled nonland cards without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut to_exile = Vec::new();
    let mut nonlands = Vec::new();
    for opp in game.opponents_of(controller) {
        let library = game.player(opp).library.clone();
        for c in library {
            to_exile.push(c);
            if !game.has_type(c, CardType::Land) {
                nonlands.push(c);
                break;
            }
        }
    }
    for c in to_exile {
        game.move_to(c, Zone::Exile);
    }
    state_based_actions(game);
    nonlands.retain(|&c| game.obj(c).zone == Zone::Exile);

    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, controller, nonlands)
}
