//! Rigo, Streetwise Mentor: "Rigo, Streetwise Mentor enters with a shield counter on it. Whenever you attack a player
//! or planeswalker with one or more creatures with power 1 or less, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RigoStreetwiseMentor.RigoStreetwiseMentorTriggeredAbility",
    "new AttacksWithCreaturesTriggeredAbility(new DrawCardSourceControllerEffect(1), 1)",
    attacked_with_small_creature,
)];

/// Matches when you attack a player or planeswalker with at least one creature with power 1 or less.
fn attacked_with_small_creature(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    if game.active != Some(you) {
        return false;
    }
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        o.controller == you
            && o.attacking.is_some()
            && o.attacking_pw.is_none_or(|(pw, _)| game.has_type(pw, CardType::Planeswalker))
            && game.power_toughness(id).0 <= 1
    })
}
