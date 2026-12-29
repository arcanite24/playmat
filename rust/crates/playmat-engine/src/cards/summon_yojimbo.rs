//! Summon: Yojimbo: X is the number of opponents who control a creature with power 4 or greater.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("SummonYojimbo.SummonYojimboValue", opponents_with_big_creature),
];

fn opponents_with_big_creature(game: &Game, you: Seat, _src: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .filter(|&opp| {
            game.battlefield.iter().copied().any(|id| {
                let o = game.obj(id);
                !o.phased_out
                    && o.controller == opp
                    && game.has_type(id, CardType::Creature)
                    && game.power_toughness(id).0 >= 4
            })
        })
        .count() as i32
}
