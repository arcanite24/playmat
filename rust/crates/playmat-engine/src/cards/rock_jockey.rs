//! Rock Jockey: "You can't cast this spell if you've played a land this turn. You can't play lands if you've cast
//! Rock Jockey this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("RockJockey.RockJockeyEffect", Rule::CantPlayLands(cant_play_lands))];

fn cant_play_lands(game: &Game, cx: &StaticCx, seat: Seat) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && seat == cx.controller
        && game.watch.spells.iter().any(|s| s.caster == seat && s.card == cx.source)
}
