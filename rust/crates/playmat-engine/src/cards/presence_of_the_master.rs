//! Presence of the Master: "Whenever a player casts an enchantment spell, counter it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PresenceOfTheMaster.PresenceOfTheMasterTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new CounterEffect(), StaticFilters.FILTER_SPELL, false, SetTargetPointer.SPELL)",
        is_enchantment_spell,
    ),
    Handler::effect("PresenceOfTheMaster.CounterEffect", counter_target),
];

fn is_enchantment_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell.or_else(|| item.targets.first().and_then(|ts| ts.first()).and_then(|t| match *t {
        Target::Obj(o) => Some(o),
        _ => None,
    })) else {
        return false;
    };
    game.has_type(spell, CardType::Enchantment)
}

fn counter_target(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, &[EffectDef::CounterTargetEffect]);
    if d.stopped() {
        return None;
    }
    Some(())
}
