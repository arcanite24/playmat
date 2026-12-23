//! Public Enemy: "All creatures attack enchanted creature's controller each combat if able. When enchanted creature
//! dies, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::requirement(
    "PublicEnemy.PublicEnemyEffect",
    applies,
    &[
        Require::MustAttack(must_attack),
        Require::MustAttackPlayer(must_attack_player),
    ],
)];

fn enchanted_controller(game: &Game, cx: &StaticCx) -> Option<Seat> {
    let ench = game.obj(cx.source);
    if ench.zone != Zone::Battlefield {
        return None;
    }
    let (target, zcc) = ench.attached_to?;
    let t = game.obj(target);
    if t.zone != Zone::Battlefield || t.zcc != zcc {
        return None;
    }
    Some(t.controller)
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(target_controller) = enchanted_controller(game, cx) else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller != target_controller
}

fn must_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn must_attack_player(game: &Game, cx: &StaticCx, _id: ObjId) -> Option<Seat> {
    enchanted_controller(game, cx)
}
