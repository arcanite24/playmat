//! Avatar Roku, Firebender: "Whenever a player attacks, add six {R}. Until end of combat, you don't lose this mana
//! as steps end."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AvatarRokuFirebender.AvatarRokuFirebenderTriggeredAbility",
        "new AttacksAllTriggeredAbility(new AvatarRokuFirebenderEffect(), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.NONE, false)",
        any_attacker,
    ),
    Handler::effect("AvatarRokuFirebender.AvatarRokuFirebenderEffect", add_combat_red),
];

fn any_attacker(_game: &Game, _item: &StackItem) -> bool {
    true
}

fn add_combat_red(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let p = game.player_mut(cx.controller());
    p.mana_pool.colored[Color::R.index()] += 6;
    p.combat_red += 6;
    Some(())
}
