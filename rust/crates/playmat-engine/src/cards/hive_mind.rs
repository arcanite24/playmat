//! Hive Mind: "Whenever a player casts an instant or sorcery spell, each other player copies that spell. Each of those
//! players may choose new targets for their copy."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "HiveMind.HiveMindTriggeredAbility",
        "new SpellCastAllTriggeredAbility(new HiveMindEffect(), StaticFilters.FILTER_SPELL_AN_INSTANT_OR_SORCERY, false, SetTargetPointer.SPELL)",
        any_batch,
    ),
    Handler::effect("HiveMind.HiveMindEffect", copy_for_others),
];

fn copy_for_others(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let Some(original) = game
        .stack
        .iter()
        .rev()
        .find(|s| s.card == spell && s.ability.is_none() && s.delayed.is_none())
        .cloned()
    else {
        return Some(());
    };
    let caster = original.controller;
    let seats = game.seats();
    for k in 1..seats {
        let p = (caster + k) % seats;
        if game.player(p).lost {
            continue;
        }
        copy_spell(game, d, &original, p);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
