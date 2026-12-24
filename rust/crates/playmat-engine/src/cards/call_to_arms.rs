//! Call to Arms: the chosen color must be uniquely most common among the chosen player's nontoken permanents for its
//! bonus to apply.

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("CallToArms.CallToArmsCondition", chosen_color_is_most_common),
    Handler::trigger("CallToArms.CallToArmsStateTriggeredAbility", "StateTriggeredAbility", no_longer_most_common),
];

fn chosen_color_is_most_common(game: &Game, _you: Seat, source: ObjId) -> bool {
    let object = game.obj(source);
    let Some(player) = object.chosen_player else { return false };
    let Some(chosen) = super::hall_of_triumph::chosen_color(game, source) else { return false };
    let mut counts = [0usize; 5];
    for &id in game.battlefield.iter() {
        let permanent = game.obj(id);
        if permanent.controller != player || permanent.token {
            continue;
        }
        for color in game.colors(id) {
            if let Some(index) = Color::ALL.iter().position(|candidate| *candidate == color) {
                counts[index] += 1;
            }
        }
    }
    let Some(index) = Color::ALL.iter().position(|color| *color == chosen) else { return false };
    let most_common = counts.iter().copied().max().unwrap_or(0);
    counts[index] == most_common && counts.iter().filter(|&&count| count == most_common).count() == 1
}

/// A state trigger resolves even if the chosen color becomes uniquely most common after it triggers.
fn no_longer_most_common(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|resolving| resolving.card == item.card && resolving.ability == item.ability)
    {
        return true;
    }
    !chosen_color_is_most_common(game, item.controller, item.card)
}
