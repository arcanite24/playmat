//! Invoke Prejudice: "Whenever an opponent casts a creature spell that doesn't share a color with a creature you
//! control, counter that spell unless that player pays {X}, where X is its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "InvokePrejudice.InvokePrejudiceTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new InvokePrejudiceEffect(), StaticFilters.FILTER_SPELL_A_CREATURE, false)",
        check_unshared_color,
    ),
    Handler::effect("InvokePrejudice.InvokePrejudiceEffect", apply),
];

/// Matches an opponent's creature spell that doesn't share a color with any creature you control.
fn check_unshared_color(game: &Game, item: &StackItem) -> bool {
    let Some(spell) = item.cast_spell else {
        return false;
    };
    let caster = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none())
        .map_or(game.obj(spell).controller, |i| i.controller);
    if caster == item.controller {
        return false;
    }
    let spell_colors = game.colors(spell);
    !game.battlefield.iter().any(|&o| {
        !game.obj(o).phased_out
            && game.obj(o).controller == item.controller
            && game.has_type(o, CardType::Creature)
            && game.colors(o).iter().any(|c| spell_colors.contains(c))
    })
}

/// Counters the triggering spell unless its controller pays generic mana equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let Some(spell_item) = game.stack.iter().find(|i| i.card == spell && i.ability.is_none()).cloned() else {
        return Some(());
    };
    let cost = &game.obj(spell).def.cost;
    let mv = (cost.mana_value() as i32 + spell_item.x * cost.x as i32).max(0);
    let effect = EffectDef::CounterUnlessPaysEffect {
        cost: vec![CostDef::ManaCost { cost: format!("{{{mv}}}") }],
        generic: None,
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run_on(game, d, &[effect], vec![Target::Obj(spell)]);
    if d.stopped() {
        return None;
    }
    Some(())
}
