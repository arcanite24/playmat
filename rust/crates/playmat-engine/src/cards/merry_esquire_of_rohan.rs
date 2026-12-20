//! Merry, Esquire of Rohan: "Haste. Merry, Esquire of Rohan has first strike as long as it's equipped. Whenever you
//! attack with Merry and another legendary creature, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MerryEsquireOfRohan.MerryEsquireOfRohanTriggeredAbility",
    "new AttacksTriggeredAbility(new DrawCardSourceControllerEffect(1), false)",
    with_another_legendary,
)];

/// `DECLARED_ATTACKERS` with this creature and another legendary creature attacking.
/// Checked only as it triggers; as it resolves it holds.
fn with_another_legendary(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    attackers(game).iter().any(|&a| {
        a != t.card
            && game.obj(a).zone == Zone::Battlefield
            && game.has_supertype(a, "LEGENDARY")
            && game.has_type(a, CardType::Creature)
    })
}
