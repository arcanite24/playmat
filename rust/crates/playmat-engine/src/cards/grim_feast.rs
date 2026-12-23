//! Grim Feast: "At the beginning of your upkeep, Grim Feast deals 1 damage to you. Whenever a creature is put into
//! an opponent's graveyard from the battlefield, you gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "GrimFeast.GrimFeastTriggeredAbility",
        "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new GrimFeastEffect(), false, filter, true, false)",
        any_batch,
    ),
    Handler::effect("GrimFeast.GrimFeastEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    let toughness = game.power_toughness(creature).1;
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
