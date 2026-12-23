//! Dragon Cultist: "Commander creatures you own have 'At the beginning of your end step, if a source you
//! controlled dealt 5 or more damage this turn, create a 4/4 red Dragon creature token with flying.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("DragonCultist.DragonCultistCondition", check)];

/// True if any single source controlled by `you` dealt 5 or more total damage this turn.
fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut totals: Vec<((ObjId, u32), i32)> = Vec::new();
    for d in &game.watch.damage {
        if d.source_controller != you || d.amount <= 0 {
            continue;
        }
        let key = (d.source, d.source_zcc);
        match totals.iter_mut().find(|(k, _)| *k == key) {
            Some((_, sum)) => *sum += d.amount,
            None => totals.push((key, d.amount)),
        }
    }
    totals.into_iter().any(|(_, sum)| sum >= 5)
}
