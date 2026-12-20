//! Invasion of Kylem // Valor's Reach Tag Team: the token trigger on the back face's Warrior tokens:
//! "Whenever this creature and at least one other creature token attack, put a +1/+1 counter on this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ValorsReachTagTeamToken.ValorsReachTagTeamTokenTriggeredAbility",
    "new AttacksTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()))",
    attacks_with_other_token,
)];

/// True when this creature and at least one other creature token are declared attackers together.
/// Skips re-checking on resolution to match Java's `checkTrigger` semantics.
fn attacks_with_other_token(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let self_id = item.card;
    game.obj(self_id).attacking.is_some()
        && game.battlefield.iter().copied().any(|id| {
            if id == self_id {
                return false;
            }
            let o = game.obj(id);
            o.token && o.attacking.is_some() && game.has_type(id, CardType::Creature)
        })
}
