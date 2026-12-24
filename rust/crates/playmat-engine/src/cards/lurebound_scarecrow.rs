//! Lurebound Scarecrow: "As Lurebound Scarecrow enters, choose a color. When you control no permanents of the
//! chosen color, sacrifice Lurebound Scarecrow."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LureboundScarecrow.LureboundScarecrowTriggeredAbility",
    "StateTriggeredAbility",
    no_chosen_color_permanents,
)];

/// CR 603.8 state trigger: fires when you control no permanents of the chosen color (no intervening-if on resolution).
fn no_chosen_color_permanents(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if game.obj(item.card).zone != Zone::Battlefield {
        return false;
    }
    let Some(color) = super::hall_of_triumph::chosen_color(game, item.card) else {
        return false;
    };
    !game.battlefield.iter().any(|&p| {
        let o = game.obj(p);
        !o.phased_out && o.controller == item.controller && game.colors(p).contains(&color)
    })
}
