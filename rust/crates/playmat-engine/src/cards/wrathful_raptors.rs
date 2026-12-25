//! Wrathful Raptors: "Trample. Whenever a Dinosaur you control is dealt damage, it deals that much damage to any
//! target that isn't a Dinosaur."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "WrathfulRaptors.WrathfulRaptorsTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new WrathfulRaptorsEffect(), new FilterControlledPermanent(SubType.DINOSAUR), SetTargetPointer.NONE, false)",
        any_batch,
    ),
    Handler::effect("WrathfulRaptors.WrathfulRaptorsEffect", deal_raptor_damage),
];

fn deal_raptor_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage <= 0 {
        return Some(());
    }
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let you = cx.controller();
    let source = game
        .watch
        .damage
        .iter()
        .rev()
        .find_map(|d| match d.to {
            Target::Obj(o)
                if game.obj(o).controller == you && game.has_subtype(o, "Dinosaur") =>
            {
                Some(o)
            }
            _ => None,
        })
        .unwrap_or_else(|| cx.source_id());
    deal_damage(game, source, target, damage, false);
    Some(())
}
