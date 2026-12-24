//! Nev, the Practical Dean: "Creatures you control with counters on them have trample. Whenever you cast your first
//! spell with {X} in its mana cost each turn, put X +1/+1 counters on Nev."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "NevThePracticalDean.NevTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new NevCountersEffect(), StaticFilters.FILTER_SPELL_A, false)",
        first_x_spell_this_turn,
    ),
    Handler::effect("NevThePracticalDean.NevCountersEffect", put_x_counters),
];

fn first_x_spell_this_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else {
        return false;
    };
    let o = game.obj(spell);
    if o.def.cost.x == 0 || o.cast_x <= 0 {
        return false;
    }
    game.watch
        .spells
        .iter()
        .find(|s| s.caster == item.controller && game.obj(s.card).def.cost.x > 0)
        .is_some_and(|s| s.card == spell)
}

fn put_x_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let x = game.obj(spell).cast_x;
    if x > 0 {
        add_counters_by(game, cx.source_id(), "+1/+1", x, Some(cx.controller()));
    }
    Some(())
}
