//! Glimmer Lens: "For Mirrodin! Whenever equipped creature and at least one other creature attack, draw a card. Equip
//! {1}{W}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GlimmerLens.GlimmerLensTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new DrawCardSourceControllerEffect(1), 2)",
    equipped_and_another_attack,
)];

/// `DECLARED_ATTACKERS` with the equipped creature and at least one other creature attacking.
/// Checked only as it triggers; as it resolves it holds.
fn equipped_and_another_attack(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(equipped) = game.attached(t.card) else {
        return false;
    };
    let all = attackers(game);
    all.contains(&equipped) && all.iter().any(|&a| a != equipped && game.obj(a).zone == Zone::Battlefield)
}
