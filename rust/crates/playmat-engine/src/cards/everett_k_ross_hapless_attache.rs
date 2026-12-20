//! Everett K. Ross, Hapless Attache: "Commander creatures you control get +1/+1 and have lifelink. Whenever an
//! opponent attacks you with two or more creatures, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EverettKRossHaplessAttache.EverettKRossHaplessAttacheTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new DrawCardSourceControllerEffect(1), 1)",
    opponent_attacks_you_with_two,
)];

/// `DECLARED_ATTACKERS` where the active opponent attacks you (or a planeswalker you control) with two or more
/// creatures. No intervening-if clause, so returns `true` on resolution.
fn opponent_attacks_you_with_two(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let you = t.controller;
    game.active.is_some_and(|a| a != you)
        && attackers(game).iter().filter(|a| game.obj(**a).attacking == Some(you)).count() >= 2
}
