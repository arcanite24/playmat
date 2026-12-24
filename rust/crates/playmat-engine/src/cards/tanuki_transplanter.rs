//! Tanuki Transplanter: "Whenever Tanuki Transplanter or equipped creature attacks, add an amount of {G} equal to
//! its power. Until end of turn, you don't lose this mana as steps and phases end. Reconfigure {3}."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TanukiTransplanter.TanukiTransplanterTriggeredAbility",
        "new AttacksAllTriggeredAbility(new TanukiTransplanterEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
        is_self_or_equipped,
    ),
    Handler::effect("TanukiTransplanter.TanukiTransplanterEffect", apply),
];

fn is_self_or_equipped(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    attacker == item.card || game.attached(item.card) == Some(attacker)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(attacker).0;
    if power < 1 {
        return Some(());
    }
    let n = power as u32;
    let p = game.player_mut(cx.controller());
    p.mana_pool.colored[Color::G.index()] += n;
    p.eot_mana.colored[Color::G.index()] += n;
    Some(())
}
