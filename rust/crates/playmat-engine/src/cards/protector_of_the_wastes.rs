//! Protector of the Wastes: "Flying. When this creature enters or becomes monstrous, exile up to two target
//! artifacts and/or enchantments controlled by different players."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ProtectorOfTheWastes.ProtectorOfTheWastesTriggeredAbility",
        "new OrTriggeredAbility(Zone.ALL, new ExileTargetEffect(), new EntersBattlefieldTriggeredAbility(null), new BecomesMonstrousSourceTriggeredAbility(null))",
        always_trigger,
    ),
    Handler::target(
        "ProtectorOfTheWastes.ProtectorOfTheWastesTarget",
        "new TargetPermanent(0, 2, StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT, false)",
        different_controllers,
    ),
];

fn always_trigger(_: &Game, _: &StackItem) -> bool {
    true
}

fn different_controllers(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    !game.chosen_before.iter().any(|t| match t {
        Target::Obj(prev) => *prev != id && game.obj(*prev).controller == ctrl,
        Target::Player(_) => false,
    })
}
