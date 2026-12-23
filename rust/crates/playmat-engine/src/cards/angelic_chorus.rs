//! Angelic Chorus: "Whenever a creature you control enters, you gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "AngelicChorus.AngelicChorusTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new AngelicChorusEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PERMANENT)",
        any_batch,
    ),
    Handler::effect("AngelicChorus.AngelicChorusEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    let o = game.obj(creature);
    let toughness = if o.zone == Zone::Battlefield {
        game.power_toughness(creature).1
    } else if let Some(t) = cx.item.lki_toughness {
        t
    } else {
        o.def.toughness
    };
    if toughness > 0 {
        gain_life(game, cx.controller(), toughness);
    }
    Some(())
}
