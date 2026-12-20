//! Eye for an Eye: "The next time a source of your choice would deal damage to you this turn, instead that source
//! deals that much damage to you and Eye for an Eye deals that much damage to that source's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EyeForAnEye.EyeForAnEyeEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(choose_source)];

/// Matches the next damage from the chosen source to the spell's controller.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|s| ev.source == Some(s))
}

/// Consumes the replacement, deals that much damage from Eye for an Eye to the chosen source's controller, and lets
/// the original damage proceed to the spell's controller (preserving combat, preventability, and lifelink tracking).
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(chosen) = cx.target_obj(game, 0) else {
        return false;
    };
    cx.set_left(game, 0);
    let controller = source_controller(game, chosen);
    deal_damage(game, cx.source, Target::Player(controller), ev.amount, false);
    false
}

/// `game.getControllerId(id)`: a spell's controller on the stack, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.stack.iter().find(|i| i.card == id && i.ability.is_none()).map_or(game.obj(id).controller, |i| i.controller)
}
