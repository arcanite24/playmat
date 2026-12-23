//! Dwarven Shrine: "Whenever a player casts a spell, Dwarven Shrine deals X damage to that player, where X is twice
//! the number of cards in all graveyards with the same name as that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "DwarvenShrine.DwarvenShrineTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new DwarvenShrineEffect(), StaticFilters.FILTER_SPELL_A, false)",
        always,
    ),
    Handler::effect("DwarvenShrine.DwarvenShrineEffect", apply),
];

fn always(_game: &Game, _item: &StackItem) -> bool {
    true
}

/// Deals twice the number of cards in all graveyards sharing the cast spell's name to that spell's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.item.cast_spell else {
        return Some(());
    };
    let name = game.obj(spell).name().to_string();
    let caster = game
        .stack
        .iter()
        .find(|i| i.card == spell && i.ability.is_none())
        .map_or(game.obj(spell).controller, |i| i.controller);
    let mut count = 0i32;
    for seat in 0..game.seats() {
        for &c in &game.player(seat).graveyard {
            if game.obj(c).name() == name {
                count += 1;
            }
        }
    }
    if count > 0 {
        deal_damage(game, cx.source_id(), Target::Player(caster), count * 2, false);
    }
    Some(())
}
