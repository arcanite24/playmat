//! Asmira counts creature cards put into your graveyard from the battlefield this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AsmiraHolyAvengerDynamicValue", creatures_died)];

fn creatures_died(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .to_graveyard
        .iter()
        .filter(|(id, _, from_battlefield)| {
            *from_battlefield
                && game.obj(*id).owner == you
                && game.has_type(*id, crate::card::CardType::Creature)
        })
        .count() as i32
}
