//! Custodi Soulcaller: "Whenever Custodi Soulcaller attacks, return target creature card with mana value X or less
//! from your graveyard to the battlefield, where X is the number of players you attacked this combat."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CustodiSoulcaller.CustodiSoulcallerValue", attacked_players_count)];

fn attacked_players_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut defenders: Vec<Seat> = game
        .watch
        .attacked_players_combat
        .iter()
        .filter_map(|&(attacker, defender)| if attacker == you { Some(defender) } else { None })
        .collect();
    defenders.sort_unstable();
    defenders.dedup();
    defenders.len() as i32
}
