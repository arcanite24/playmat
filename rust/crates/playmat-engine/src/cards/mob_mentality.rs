//! Mob Mentality: "Enchant creature. Enchanted creature has trample. Whenever all non-Wall creatures you control attack,
//! enchanted creature gets +X/+0 until end of turn, where X is the number of attacking creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MobMentality.MobMentalityTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new BoostEnchantedEffect(new AttackingCreatureCount(), StaticValue.get(0), Duration.EndOfTurn), 1)",
    all_non_walls_attacking,
)];

/// Checks that the controller is the attacking player, the Aura is still attached, and every phased-in non-Wall
/// creature the controller controls is attacking. Returns true on resolution so there is no intervening-if recheck.
fn all_non_walls_attacking(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    if game.active != Some(t.controller) || game.attached(t.card).is_none() {
        return false;
    }
    !game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        o.controller == t.controller
            && !o.phased_out
            && game.has_type(id, CardType::Creature)
            && !game.has_subtype(id, "Wall")
            && o.attacking.is_none()
    })
}
