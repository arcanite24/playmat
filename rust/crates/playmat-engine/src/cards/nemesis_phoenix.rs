//! Nemesis Phoenix: "Flying. {2}{R}: Return this card from your graveyard to the battlefield tapped and attacking.
//! Activate only during the declare attackers step and only if you're attacking two or more opponents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "NemesisPhoenix.NemesisPhoenixCondition",
    attacking_two_opponents,
)];

fn attacking_two_opponents(game: &Game, you: Seat, _source: ObjId) -> bool {
    if game.step != Some(Step::DeclareAttackers) {
        return false;
    }
    let mut attacked: Vec<Seat> = Vec::new();
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller != you {
            continue;
        }
        if let Some(defender) = o.attacking {
            if defender != you && !attacked.contains(&defender) {
                attacked.push(defender);
            }
        }
    }
    attacked.len() >= 2
}
