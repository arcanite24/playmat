//! Detritivore: "Detritivore's power and toughness are each equal to the number of nonbasic land cards in your
//! opponents' graveyards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Detritivore.NonBasicLandsInOpponentsGraveyards", nonbasic_lands)];

fn nonbasic_lands(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|seat| *seat != you)
        .flat_map(|seat| game.player(seat).graveyard.iter())
        .filter(|id| {
            let def = &game.obj(**id).def;
            def.is(CardType::Land)
                && !def.supertypes.iter().any(|supertype| supertype == "BASIC" || supertype == "Basic")
        })
        .count() as i32
}
