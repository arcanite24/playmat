//! Gravestorm: "At the beginning of your upkeep, target opponent may exile a card from their graveyard. If that player
//! doesn't, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Gravestorm.GravestormEffect", apply)];

/// Target opponent may exile a card from their graveyard; if they do not, the controller may draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut exiled = false;
    if choose_use(game, d, opp, "Exile a card from your graveyard?")? {
        let grave: Vec<ObjId> = game.player(opp).graveyard.clone();
        if !grave.is_empty() {
            let chosen = choose_cards(game, d, opp, &grave, &grave, 1, 1, "card from your graveyard")?;
            if let Some(&card) = chosen.first() {
                if game.obj(card).zone == Zone::Graveyard {
                    game.move_to(card, Zone::Exile);
                    exiled = game.obj(card).zone == Zone::Exile;
                }
            }
        }
    }
    if !exiled && choose_use(game, d, you, "Draw a card?")? {
        draw(game, you, 1);
    }
    Some(())
}
