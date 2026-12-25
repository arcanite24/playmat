//! Renegade Doppelganger: "Whenever another creature you control enters, you may have Renegade Doppelganger become
//! a copy of that creature until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RenegadeDoppelganger.RenegadeDoppelgangerTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new RenegadeDoppelgangerEffect(), StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE, true, SetTargetPointer.PERMANENT)",
        any_batch,
    ),
    Handler::effect("RenegadeDoppelganger.RenegadeDoppelgangerEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0).or(cx.item.entering) else {
        return Some(());
    };
    let o = game.obj(target);
    let copy = if o.zone == Zone::Battlefield {
        o.copiable()
    } else if let Some(lki) = &o.lki_def {
        lki.clone()
    } else {
        o.copiable()
    };
    become_copy_until_end_of_turn(game, cx.source_id(), copy);
    Some(())
}
