//! Maeve, Insidious Singer: "{2}{U}: Goad target creature. Whenever that creature attacks one of your opponents this
//! turn, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MaeveInsidiousSinger.MaeveInsidiousSingerTriggeredAbility",
    "new AttacksAllTriggeredAbility(new DrawCardSourceControllerEffect(1), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    delayed_check,
)];

/// Checks that the attacking creature is the one targeted when Maeve's ability resolved and that it is attacking an
/// opponent directly (no intervening-if recheck on resolution).
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(chosen)) = dt.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let chosen_zcc = dt.target_zcc.first().and_then(|zs| zs.first()).copied().unwrap_or(0);
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    attacker == chosen
        && o.zcc == chosen_zcc
        && o.attacking.is_some_and(|p| p != item.controller)
        && o.attacking_pw.is_none()
}
