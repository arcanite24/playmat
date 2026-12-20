//! Curse of the Forsaken: "Enchant player. Whenever a creature attacks enchanted player, its controller gains 1
//! life."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CurseOfTheForsaken.CurseOfTheForsakenTriggeredAbility",
        "new AttacksAllTriggeredAbility(new CurseOfTheForsakenGainLifeEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
        attacks_enchanted_player,
    ),
    Handler::effect("CurseOfTheForsaken.CurseOfTheForsakenGainLifeEffect", apply),
];

/// `ATTACKER_DECLARED` where the attacking creature is attacking the enchanted player directly (not a planeswalker).
/// Checked only as it triggers so removing the attacker before resolution still lets its controller gain 1 life.
fn attacks_enchanted_player(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let Some(enchanted) = game.attached_player(t.card) else {
        return false;
    };
    let o = game.obj(attacker);
    o.attacking == Some(enchanted) && o.attacking_pw.is_none()
}

/// Gives the attacking creature's controller 1 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(attacker)) = cx.item.targets.first().and_then(|g| g.first()).copied() else {
        return Some(());
    };
    let ctrl = game.obj(attacker).controller;
    gain_life(game, ctrl, 1);
    Some(())
}
