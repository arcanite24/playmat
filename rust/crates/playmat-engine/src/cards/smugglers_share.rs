//! Smuggler's Share: "At the beginning of each end step, draw a card for each opponent who drew two or more cards
//! this turn, then create a Treasure token for each opponent who had two or more lands enter under their control
//! this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("SmugglersShare.SmugglersShareDrawValue", draw_count),
    Handler::value("SmugglersShare.SmugglersShareTreasureValue", treasure_count),
];

fn draw_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .filter(|&opp| game.player(opp).drawn >= 2)
        .count() as i32
}

fn treasure_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.opponents_of(you)
        .into_iter()
        .filter(|&opp| {
            let lands = game
                .watch
                .entered_permanents
                .iter()
                .filter(|&&(id, zcc, ctrl)| {
                    if ctrl != opp {
                        return false;
                    }
                    let obj = game.obj(id);
                    if obj.zcc == zcc && obj.zone == Zone::Battlefield {
                        game.has_type(id, CardType::Land)
                    } else {
                        obj.lki_def.as_ref().map_or_else(|| obj.def.is(CardType::Land), |ld| ld.is(CardType::Land))
                    }
                })
                .count();
            lands >= 2
        })
        .count() as i32
}
