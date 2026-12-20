//! Goldbug, Humanity's Ally // Goldbug, Scrappy Scout: "Whenever Goldbug and at least one Human attack, draw a card
//! and convert Goldbug."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GoldbugHumanitysAlly.GoldbugScrappyScoutTriggeredAbility",
    "new AttacksTriggeredAbility(new DrawCardSourceControllerEffect(1))",
    attacks_with_human,
)];

/// `DECLARED_ATTACKERS` where this permanent and at least one Human are attacking.
fn attacks_with_human(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    attackers(game).into_iter().any(|id| game.has_subtype(id, "Human"))
}
