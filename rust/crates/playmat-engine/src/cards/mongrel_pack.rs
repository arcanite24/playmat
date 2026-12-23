//! Mongrel Pack: "When Mongrel Pack dies during combat, create four 1/1 green Hound creature tokens."
//! (`MongrelPackAbility`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MongrelPack.MongrelPackAbility",
    "new DiesSourceTriggeredAbility(new CreateTokenEffect(new GreenDogToken(), 4))",
    dies_during_combat,
)];

fn dies_during_combat(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    )
}
