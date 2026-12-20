//! Killian, Decisive Mentor: "Whenever an enchantment you control enters, tap up to one target creature and goad it.
//! Whenever one or more creatures that are enchanted by an Aura you control attack, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "KillianDecisiveMentor.KillianDecisiveMentorTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new DrawCardSourceControllerEffect(1), 1)",
    enchanted_by_your_aura_attacks,
)];

/// `DECLARED_ATTACKERS` where at least one attacking creature is enchanted by an Aura you control.
fn enchanted_by_your_aura_attacks(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    attackers(game).into_iter().any(|id| {
        game.attachments(id).any(|a| game.obj(a).controller == you && game.has_subtype(a, "Aura"))
    })
}
