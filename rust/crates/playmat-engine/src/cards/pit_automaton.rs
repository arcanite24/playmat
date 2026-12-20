//! Pit Automaton: "Defender. {T}: Add {C}{C}. Spend this mana only to activate abilities. {2}, {T}: When you next
//! activate an exhaust ability this turn, copy it. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PitAutomaton.PitAutomatonTriggeredAbility",
    "new ActivateAbilityTriggeredAbility(new CopyTargetStackObjectEffect(true), StaticFilters.FILTER_SPELL_OR_ABILITY, SetTargetPointer.SPELL)",
    is_exhaust,
)];

/// `ACTIVATED_ABILITY` by you where the stack object's ability is an `ExhaustAbility` (not a mana ability, which
/// never uses the stack). Not rechecked on resolve (`DelayedTriggeredAbility` has no intervening if).
fn is_exhaust(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    let Some(Target::Obj(id)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    let Some(stack_obj) =
        game.stack.iter().rev().find(|i| i.card == *id && i.controller == item.controller && i.ability.is_some())
    else {
        return false;
    };
    let Some((idx, _)) = stack_obj.ability else {
        return false;
    };
    matches!(game.item_def(stack_obj).abilities.get(idx), Some(AbilityDef::ExhaustAbility { once: false, .. }))
}
