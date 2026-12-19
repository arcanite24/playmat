//! Inniaz, the Gale Force: "Whenever three or more creatures you control with flying attack, each player gains
//! control of a nonland permanent of your choice controlled by the player to their right."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InniazTheGaleForce.InniazTheGaleForceEffect", apply)];

/// Chooses one nonland permanent controlled by each active player (if any), then simultaneously transfers control of
/// each chosen permanent to the next player in turn order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let players: Vec<Seat> = (0..game.seats())
        .map(|k| (ctrl + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    if players.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let mut pairs: Vec<(Seat, Option<ObjId>)> = Vec::with_capacity(players.len());
    for (i, &right) in players.iter().enumerate() {
        let left = players[(i + 1) % players.len()];
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == right && !game.has_type(id, CardType::Land))
            .collect();
        let chosen = if candidates.is_empty() {
            None
        } else {
            choose_cards(game, d, ctrl, &candidates, &candidates, 1, 1, &rule)?.first().copied()
        };
        pairs.push((left, chosen));
    }
    for (left, chosen) in pairs {
        let Some(perm) = chosen else {
            continue;
        };
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(perm).controller;
        let zcc = game.obj(perm).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: perm,
            zcc,
            to: left,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        if before != left {
            set_controller(game, perm, left);
        }
    }
    refresh_control(game);
    Some(())
}
