//! Reparations: "Whenever an opponent casts a spell that targets you or a creature you control, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Reparations.ReparationsTriggeredAbility",
    "new SpellCastOpponentTriggeredAbility(Zone.BATTLEFIELD, new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_SPELL_A, true, SetTargetPointer.SPELL)",
    targets_you_or_your_creature,
)];

/// Checks that the opponent's cast spell targets you or a creature you control. Once this trigger is resolving, allow
/// it through even if the spell has already left the stack.
fn targets_you_or_your_creature(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(spell) = t.cast_spell.or_else(|| match t.targets.first().and_then(|g| g.first()) {
        Some(Target::Obj(o)) => Some(*o),
        _ => None,
    }) else {
        return false;
    };
    let Some(stack_item) =
        game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    stack_item.targets.iter().flatten().any(|target| match target {
        Target::Player(p) => *p == t.controller,
        Target::Obj(o) => {
            let obj = game.obj(*o);
            obj.zone == Zone::Battlefield && obj.controller == t.controller && game.has_type(*o, CardType::Creature)
        }
    })
}
