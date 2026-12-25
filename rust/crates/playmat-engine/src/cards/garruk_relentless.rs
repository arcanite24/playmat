//! Garruk Relentless: "When Garruk Relentless has two or fewer loyalty counters on him, transform him."
//! "0: Garruk Relentless deals 3 damage to target creature. That creature deals damage equal to its power to him."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger("GarrukRelentless.GarrukRelentlessStateTrigger", "StateTriggeredAbility", two_or_fewer_loyalty),
    Handler::effect("GarrukRelentless.GarrukRelentlessDamageEffect", deal_back),
];

fn two_or_fewer_loyalty(game: &Game, item: &StackItem) -> bool {
    let o = game.obj(item.card);
    o.zone == Zone::Battlefield
        && item.ability.is_none_or(|(_, zcc)| o.zcc == zcc)
        && o.counter("loyalty") <= 2
}

fn deal_back(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    let power = game.power_toughness(creature).0;
    if power > 0 {
        deal_damage(game, creature, Target::Obj(cx.source_id()), power, false);
    }
    Some(())
}
