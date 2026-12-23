//! Vengeful Archon: "{X}: Prevent the next X damage that would be dealt to you this turn. If damage is prevented
//! this way, Vengeful Archon deals that much damage to target player or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "VengefulArchon.VengefulArchonEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(start)];

fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map(|item| item.x).unwrap_or(0);
    cx.set_left(game, x);
    Some(cx.targets.to_vec())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.left(game, 0) > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let left = cx.left(game, 0);
    let prevented = cx.prevent(ev, left);
    cx.set_left(game, left - prevented);
    if prevented > 0 {
        if let Some(o) = cx.target_obj(game, 0).filter(|&o| game.obj(o).zone == Zone::Battlefield) {
            deal_damage(game, cx.source, Target::Obj(o), prevented, false);
        } else if let Some(p) = cx.target_player(0) {
            deal_damage(game, cx.source, Target::Player(p), prevented, false);
        }
    }
    false
}
