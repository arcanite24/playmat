//! Minas Tirith: "Minas Tirith enters the battlefield tapped unless you control a legendary creature. {T}: Add {W}.
//! {1}{W}, {T}: Draw a card. Activate only if you attacked with two or more creatures this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MinasTirith.MinasTirithCondition", check)];

/// True if `you` declared two or more attackers this turn.
fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut seen: Vec<(ObjId, u32)> = Vec::new();
    for &(att, zcc, def_seat) in &game.watch.attacked_players {
        if def_seat != you && !seen.contains(&(att, zcc)) {
            let ctrl = if game.obj(att).zcc == zcc {
                game.obj(att).controller
            } else {
                game.watch
                    .left_battlefield
                    .iter()
                    .find(|l| l.id == att && l.zcc == zcc)
                    .map_or_else(|| game.obj(att).owner, |l| l.controller)
            };
            if ctrl == you {
                seen.push((att, zcc));
            }
        }
    }
    seen.len() >= 2
}
