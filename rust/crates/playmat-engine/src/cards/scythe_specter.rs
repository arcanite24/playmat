//! Scythe Specter: "Whenever Scythe Specter deals combat damage to a player, each opponent discards a card. Each player
//! who discarded a card with the highest mana value among cards discarded this way loses life equal to that mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScytheSpecter.ScytheSpecterEffect", apply)];

/// Each living opponent discards a card; each player who discarded a card tied for the highest mana value loses that
/// much life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut discarded: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for i in 1..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let gone = discard(game, d, p, 1);
        if d.stopped() {
            return None;
        }
        discarded.push((p, gone));
    }
    let highest_mv = discarded
        .iter()
        .flat_map(|(_, cards)| cards.iter())
        .map(|c| game.obj(*c).def.mana_value() as i32)
        .max()
        .unwrap_or(-1);
    if highest_mv < 0 {
        return Some(());
    }
    for (opp, cards) in discarded {
        if cards.iter().any(|c| game.obj(*c).def.mana_value() as i32 == highest_mv) {
            lose_life(game, opp, highest_mv);
        }
    }
    Some(())
}
