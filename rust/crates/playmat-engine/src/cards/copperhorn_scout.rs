//! Copperhorn Scout: "Whenever Copperhorn Scout attacks, untap each other creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CopperhornScout.CopperhornScoutTriggeredAbility",
        "new AttacksTriggeredAbility(new CopperhornScoutUntapEffect(), false)",
        any_batch,
    ),
    Handler::effect("CopperhornScout.CopperhornScoutUntapEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let ids: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    for id in ids {
        untap(game.obj_mut(id));
    }
    Some(())
}
