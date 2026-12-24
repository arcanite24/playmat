//! Anathemancer deals damage equal to the targeted player's nonbasic lands.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Anathemancer.AnathemancerCount", nonbasic_lands)];

fn nonbasic_lands(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(Target::Player(player)) =
        game.resolving_item.as_ref().and_then(|item| item.targets.first()?.first().copied())
    else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&id| {
            let obj = game.obj(id);
            obj.controller == player
                && game.has_type(id, CardType::Land)
                && !obj.def.supertypes.iter().any(|supertype| supertype == "BASIC")
        })
        .count() as i32
}
