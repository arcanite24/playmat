//! Charnel Serenade: "Surveil 3, then return a creature card from your graveyard to the battlefield with a finality
//! counter on it. Exile Charnel Serenade with three time counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CharnelSerenade.CharnelSerenadeEffect", apply)];

/// Lets the controller choose a creature card from their graveyard and return it to the battlefield with a finality
/// counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let graveyard = game.player(controller).graveyard.clone();
    let possible: Vec<ObjId> =
        graveyard.iter().copied().filter(|&c| game.has_type(c, crate::card::CardType::Creature)).collect();
    if possible.is_empty() {
        return Some(());
    }
    let msg = "Return a creature card from your graveyard to the battlefield with a finality counter on it";
    game.set_card_prompt(msg, &graveyard);
    let chosen = choose_cards(game, d, controller, &graveyard, &possible, 1, 1, "");
    game.card_prompt = None;
    let chosen = chosen?;
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, controller, false);
            if game.obj(c).zone == Zone::Battlefield {
                add_counters_by(game, c, "finality", 1, Some(controller));
            }
        }
    }
    Some(())
}
