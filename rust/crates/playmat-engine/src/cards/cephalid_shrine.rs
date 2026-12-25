//! Cephalid Shrine: "Whenever a player casts a spell, counter that spell unless that player pays {X}, where X is the
//! number of cards in all graveyards with the same name as the spell."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CephalidShrine.CephalidShrineTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new CephalidShrineEffect(), StaticFilters.FILTER_SPELL, false, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("CephalidShrine.CephalidShrineEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let on_stack = game.stack.iter().any(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    if !on_stack {
        return Some(());
    }
    let name = game.obj(spell).def.name.clone();
    let count: i32 = (0..game.seats())
        .flat_map(|s| game.player(s).graveyard.iter().copied())
        .filter(|&c| game.obj(c).def.name == name)
        .count() as i32;
    let e = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(Amount::Fixed(count)),
        exile: false,
        if_they_do: Vec::new(),
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(spell)]);
    if d.stopped() {
        return None;
    }
    Some(())
}
