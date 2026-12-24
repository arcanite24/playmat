//! Shriveling Rot: "Choose one: Until end of turn, whenever a creature is dealt damage, destroy it. Until end of turn,
//! whenever a creature dies, that creature's controller loses life equal to its toughness. Entwine {2}{B}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ShrivelingRot.ShrivelingRotDestroyTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new DestroyTargetEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
        any_batch,
    ),
    Handler::trigger(
        "ShrivelingRot.ShrivelingRotLoseLifeTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new ShrivelingRotEffect(), false, StaticFilters.FILTER_PERMANENT_A_CREATURE, true)",
        any_batch,
    ),
    Handler::effect("ShrivelingRot.ShrivelingRotEffect", lose_life_toughness),
];

/// That creature's controller loses life equal to its toughness as it last existed on the battlefield.
fn lose_life_toughness(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((died, died_controller)) = cx.item.died.or_else(|| cx.obj(0).map(|id| (id, game.obj(id).controller)))
    else {
        return Some(());
    };
    let toughness = game.obj(died).toughness_lki.unwrap_or(game.obj(died).def.toughness);
    if toughness > 0 {
        lose_life(game, died_controller, toughness);
    }
    Some(())
}
