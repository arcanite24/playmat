//! Scrambleverse: "For each nonland permanent, choose a player at random. Then each player gains control of each
//! permanent for which they were chosen. Untap those permanents."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("Scrambleverse.ScrambleverseEffect", apply)];

/// For each nonland permanent on the battlefield, picks a player at random, permanently gives them control of it, and
/// untaps it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game.players.len();
    let mut players = Vec::with_capacity(count);
    for i in 0..count {
        players.push((you + i) % count);
    }
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.has_type(*o, CardType::Land))
        .collect();
    for perm in permanents {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let idx = if players.len() > 1 { game.rng.next_int_bound(players.len() as i32) as usize } else { 0 };
        let to = players[idx];
        let zcc = game.obj(perm).zcc;
        let before = game.obj(perm).controller;
        game.control_changes.push(ControlChange {
            target: perm,
            zcc,
            to,
            before,
            until: ControlUntil::Forever,
        });
        set_controller(game, perm, to);
        untap_permanent(game, perm);
    }
    Some(())
}
