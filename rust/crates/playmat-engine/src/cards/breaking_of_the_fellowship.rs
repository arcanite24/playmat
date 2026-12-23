//! Breaking of the Fellowship: "Target creature an opponent controls deals damage equal to its power to another
//! target creature that player controls. The Ring tempts you."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BreakingOfTheFellowship.BreakingOfTheFellowshipEffect", apply),
    Handler::target(
        "BreakingOfTheFellowship.BreakingOfTheFellowshipSecondTarget",
        "new TargetPermanent(StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE)",
        can_target_second,
    ),
];

/// First target creature deals damage equal to its power to the second target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(first) = cx.obj(0) else { return Some(()) };
    if game.obj(first).zone != Zone::Battlefield {
        return Some(());
    }
    let damage = game.power_toughness(first).0;
    if damage > 0 {
        if let Some(second) = cx.obj(1) {
            if game.obj(second).zone == Zone::Battlefield {
                deal_damage(game, first, Target::Obj(second), damage, false);
            }
        }
    }
    Some(())
}

/// Second target must be a different creature controlled by the same opponent as the first target.
fn can_target_second(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Obj(first)) = game.chosen_before.first().copied() else {
        return true;
    };
    if id == first {
        return false;
    }
    game.obj(id).zone == Zone::Battlefield
        && game.obj(first).zone == Zone::Battlefield
        && game.obj(id).controller == game.obj(first).controller
}
