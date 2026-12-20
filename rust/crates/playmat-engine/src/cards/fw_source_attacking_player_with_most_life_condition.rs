//! `SourceAttackingPlayerWithMostLifeCondition`: true if the source is attacking a player
//! who has the most life or is tied for the most life among living players.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SourceAttackingPlayerWithMostLifeCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield || o.attacking_pw.is_some() {
        return false;
    }
    let Some(def_seat) = o.attacking else {
        return false;
    };
    if game.player(def_seat).lost {
        return false;
    }
    let max_life = (0..game.seats())
        .filter(|s| !game.player(*s).lost)
        .map(|s| game.player(s).life)
        .max()
        .unwrap_or(i32::MIN);
    game.player(def_seat).life == max_life
}
