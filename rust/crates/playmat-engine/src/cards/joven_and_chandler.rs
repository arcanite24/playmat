//! Joven and Chandler: "Whenever an artifact is put into a graveyard from the battlefield, put a number of +1/+1
//! counters equal to that artifact's mana value on Joven and Chandler."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("JovenAndChandler.JovenAndChandlerManaValue", died_mv)];

fn died_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some((died, _)) = game
        .resolving_item
        .as_ref()
        .or(game.checking_item.as_ref())
        .and_then(|i| i.died)
    else {
        return 0;
    };
    let o = game.obj(died);
    o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
}
