//! Reverse Polarity: "You gain X life, where X is twice the damage dealt to you so far this turn by artifacts."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ReversePolarity.ReversePolarityAmount", amount)];

/// Twice the total damage dealt to `you` so far this turn by artifact permanents.
fn amount(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| {
            d.to == Target::Player(you)
                && d.amount > 0
                && {
                    let o = game.obj(d.source);
                    o.zone == Zone::Battlefield && o.zcc == d.source_zcc && game.has_type(d.source, CardType::Artifact)
                }
        })
        .map(|d| d.amount)
        .sum();
    total * 2
}
