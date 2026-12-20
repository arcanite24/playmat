//! Goblin Cadets: "Whenever Goblin Cadets blocks or becomes blocked, target opponent gains control of it.
//! (This removes it from combat.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "GoblinCadets.GoblinCadetsChangeControlEffect",
    never,
    Layer::Ability(no_abilities),
)
.on_start(change_control)];

/// Permanently transfers control of Goblin Cadets to the targeted opponent and removes it from combat.
fn change_control(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(opp) = cx.target_player(0) else { return Some(Vec::new()) };
    let src = cx.source;
    if game.obj(src).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: opp,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != opp {
        set_controller(game, src, opp);
    }
    refresh_control(game);
    Some(Vec::new())
}

fn never(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn no_abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
