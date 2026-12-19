//! Juxtapose: "You and target player exchange control of the creature you each control with the highest mana value.
//! Then exchange control of artifacts the same way. If two or more permanents a player controls are tied for highest
//! mana value, their controller chooses one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Juxtapose.JuxtaposeEffect",
    never,
    Layer::Ability(no_abilities),
)
.args(&["filter", "text"])
.on_start(exchange_highest_mv)];

/// Exchanges control of the highest mana value matching permanent controlled by `cx.controller` and the targeted
/// player, letting each player choose in case of a tie.
fn exchange_highest_mv(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let you = cx.controller;
    let Some(target_player) = cx.target_player(0) else { return Some(Vec::new()) };
    if you == target_player {
        return Some(Vec::new());
    }
    // Matches Juxtapose.java lines 81-84: both players are asked before checking if both chose a permanent.
    let p1 = choose_highest_mv(game, d, you, cx)?;
    let p2 = choose_highest_mv(game, d, target_player, cx)?;
    let (Some(p1), Some(p2)) = (p1, p2) else { return Some(Vec::new()) };
    let ctrl1 = game.obj(p1).controller;
    let ctrl2 = game.obj(p2).controller;
    if ctrl1 == ctrl2 {
        return Some(Vec::new());
    }
    let zcc1 = game.obj(p1).zcc;
    let zcc2 = game.obj(p2).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: p1,
        zcc: zcc1,
        to: ctrl2,
        before: ctrl1,
        until: crate::state::ControlUntil::Forever,
    });
    game.control_changes.push(crate::state::ControlChange {
        target: p2,
        zcc: zcc2,
        to: ctrl1,
        before: ctrl2,
        until: crate::state::ControlUntil::Forever,
    });
    set_controller(game, p1, ctrl2);
    set_controller(game, p2, ctrl1);
    refresh_control(game);
    Some(Vec::new())
}

/// Finds the matching permanents controlled by `seat` tied for highest mana value, prompting `seat` if more than one.
fn choose_highest_mv(game: &mut Game, d: &mut dyn Decider, seat: Seat, cx: &StaticCx) -> Option<Option<ObjId>> {
    let candidates: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == seat && cx.matches(game, 0, id))
        .map(|id| (id, game.obj(id).def.mana_value()))
        .collect();
    let Some(max_mv) = candidates.iter().map(|&(_, mv)| mv).max() else {
        return Some(None);
    };
    let tied: Vec<ObjId> = candidates.into_iter().filter(|&(_, mv)| mv == max_mv).map(|(id, _)| id).collect();
    if tied.len() == 1 {
        return Some(Some(tied[0]));
    }
    let chosen = choose_cards(game, d, seat, &tied, &tied, 1, 1, "permanent with the highest mana value")?;
    Some(chosen.first().copied())
}

fn never(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn no_abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
