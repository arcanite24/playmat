//! Burning-Eye Zubera: "When Burning-Eye Zubera dies, if 4 or more damage was dealt to it this turn, Burning-Eye
//! Zubera deals 3 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BurningEyeZubera.BurningEyeZuberaCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let zcc = game
        .resolving_item
        .as_ref()
        .filter(|i| i.card == source)
        .and_then(|i| i.ability.map(|(_, z)| z))
        .unwrap_or_else(|| {
            let o = game.obj(source);
            if o.zone == Zone::Battlefield { o.zcc } else { o.zcc.saturating_sub(1) }
        });
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Obj(source) && d.to_zcc == zcc)
        .map(|d| d.amount)
        .sum();
    total >= 4
}
