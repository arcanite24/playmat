//! Enkira, Hostile Scavenger:
//! - "When Enkira, Hostile Scavenger enters, create two 2/2 black Zombie creature tokens."
//! - "As long as Enkira is equipped, she must be blocked if able."
//! - "Whenever Enkira and at least two Zombies attack, she gains indestructible until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EnkiraHostileScavenger.MichonneRuthlessSurvivorAbility",
    "new AttacksTriggeredAbility(new GainAbilitySourceEffect(IndestructibleAbility.getInstance(), Duration.EndOfTurn), false)",
    with_two_zombies,
)];

fn with_two_zombies(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let src = item.card;
    if game.obj(src).attacking.is_none() && game.obj(src).attacking_pw.is_none() {
        return false;
    }
    let zombies = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            (o.attacking.is_some() || o.attacking_pw.is_some()) && game.has_subtype(id, "Zombie")
        })
        .count();
    zombies >= 2
}
