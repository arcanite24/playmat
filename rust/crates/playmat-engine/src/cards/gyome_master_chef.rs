//! Gyome, Master Chef: "At the beginning of your end step, create a number of Food tokens equal to the number of
//! nontoken creatures you had enter the battlefield under your control this turn. {1}, Sacrifice a Food: Target
//! creature gains indestructible until end of turn. Tap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("GyomeMasterChef.GyomeMasterChefValue", nontoken_creatures_entered)];

/// Counts nontoken creatures that entered the battlefield under your control this turn.
fn nontoken_creatures_entered(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .entered_permanents
        .iter()
        .filter(|&&(id, _, ctrl)| {
            ctrl == you && !game.obj(id).token && game.obj(id).def.is(CardType::Creature)
        })
        .count() as i32
}
