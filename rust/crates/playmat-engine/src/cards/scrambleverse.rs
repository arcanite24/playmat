//! Scrambleverse: "For each nonland permanent, choose a player at random. Then each player gains control of each
//! permanent for which they were chosen. Untap those permanents."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("Scrambleverse.ScrambleverseEffect", apply)];

/// For each nonland permanent on the battlefield, picks a player at random, permanently gives them control of it, and
/// untaps it.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let count = game.players.len();
    // `GameState.getPlayersInRange` adds players in seat order into `PlayerList` (`CircularList`), whose `add(e)`
    // inserts at index 0; `setCurrent` does not reorder the backing list, so `players.get(i)` indexes reverse seat
    // order.
    let players: Vec<Seat> = (0..count).rev().collect();
    let permanents: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && !game.has_type(o, CardType::Land))
        .collect();
    for perm in permanents {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let idx = if players.len() > 1 { game.rng.next_int_bound(players.len() as i32) as usize } else { 0 };
        let to = players[idx];
        let zcc = game.obj(perm).zcc;
        let before = game.obj(perm).controller;
        game.control_changes.push(ControlChange { target: perm, zcc, to, before, until: ControlUntil::Forever });
        set_controller(game, perm, to);
        untap_permanent(game, perm);
    }
    Some(())
}
