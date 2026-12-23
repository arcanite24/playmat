//! Zimone, Infinite Analyst: "The first spell you cast with {X} in its mana cost each turn costs {1} less to cast for
//! each +1/+1 counter on Zimone. Whenever you cast your first spell with {X} in its mana cost each turn, put two +1/+1
//! counters on Zimone."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ZimoneInfiniteAnalyst.ZimoneTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(2)), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        is_first_x_spell,
    ),
    Handler::cost(
        "ZimoneInfiniteAnalyst.ZimoneCostReductionEffect",
        CostKind::Reduce,
        applies_cost,
        apply_cost,
    ),
];

fn has_x(game: &Game, card: ObjId) -> bool {
    game.obj(card).def.cost.x > 0
}

fn is_first_x_spell(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    if !has_x(game, spell) {
        return false;
    }
    let first = game.turn_watch.spells.iter().find(|s| s.caster == item.controller && has_x(game, s.card));
    first.is_some_and(|s| s.card == spell)
}

fn applies_cost(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || of.seat != cx.controller || of.face.cost.x == 0 {
        return false;
    }
    !game.turn_watch.spells.iter().any(|s| s.caster == cx.controller && has_x(game, s.card))
}

fn apply_cost(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let counters = game.obj(cx.source).counter("+1/+1").max(0) as u32;
    if counters > 0 {
        cost.generic = cost.generic.saturating_sub(counters);
    }
}
