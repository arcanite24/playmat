//! Ichneumon Druid: "Whenever an opponent casts an instant spell other than the first instant spell that player casts
//! each turn, Ichneumon Druid deals 4 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "IchneumonDruid.IchneumonDruidAbility",
    "new SpellCastAllTriggeredAbility(new DamageTargetEffect(4), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
    second_or_more_instant,
)];

fn is_instant_spell(game: &Game, card: ObjId, creature: bool) -> bool {
    let o = game.obj(card);
    o.def.is(CardType::Instant)
        || (!creature && o.def.adventure.as_ref().is_some_and(|a| a.is(CardType::Instant)))
        || (!creature && o.def.room.iter().any(|r| r.is(CardType::Instant)))
}

fn second_or_more_instant(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(spell) = item.cast_spell else {
        return false;
    };
    if !is_instant_spell(game, spell, game.obj(spell).def.is(CardType::Creature)) {
        return false;
    }
    let Some(Target::Player(caster)) = item.targets.first().and_then(|g| g.first().copied()) else {
        return false;
    };
    if caster == item.controller {
        return false;
    }
    game.watch
        .spells
        .iter()
        .filter(|s| s.caster == caster && is_instant_spell(game, s.card, s.creature))
        .count()
        >= 2
}
