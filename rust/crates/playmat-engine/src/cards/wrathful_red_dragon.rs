//! Wrathful Red Dragon: "Flying. Whenever a Dragon you control is dealt damage, it deals that much damage to any
//! target that isn't a Dragon."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "WrathfulRedDragon.WrathfulRedDragonTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new WrathfulRedDragonEffect(), new FilterControlledPermanent(SubType.DRAGON), SetTargetPointer.NONE, false)",
        any_batch,
    ),
    Handler::effect("WrathfulRedDragon.WrathfulRedDragonEffect", deal_dragon_damage),
];

fn deal_dragon_damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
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
            Target::Obj(o) if game.obj(o).controller == you && game.has_subtype(o, "Dragon") => {
                Some(o)
            }
            _ => None,
        })
        .unwrap_or_else(|| cx.source_id());
    deal_damage(game, source, target, damage, false);
    Some(())
}
