//! Skyboon Evangelist: "Whenever a creature with a counter on it attacks one of your opponents, that creature gains
//! flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SkyboonEvangelist.SkyboonEvangelistTriggeredAbility",
    r#"new AttacksAllTriggeredAbility(new GainAbilityTargetEffect(FlyingAbility.getInstance(), Duration.EndOfTurn).setText("that creature gains flying until end of turn"), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)"#,
    check,
)];

fn check(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    let o = game.obj(*attacker);
    o.counters.iter().any(|(_, n)| *n > 0) && o.attacking.is_some_and(|p| p != item.controller)
}
