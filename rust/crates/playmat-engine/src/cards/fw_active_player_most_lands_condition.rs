//! `ActivePlayerMostLandsCondition`: the active player controls more lands than each other player.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ActivePlayerMostLandsCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(active) = game.active else {
        return false;
    };
    let active_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == active && game.has_type(id, CardType::Land))
        .count();
    if active_lands == 0 {
        return false;
    }
    (0..game.seats()).filter(|&p| p != active).all(|other| {
        let other_lands = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == other && game.has_type(id, CardType::Land))
            .count();
        other_lands < active_lands
    })
}
