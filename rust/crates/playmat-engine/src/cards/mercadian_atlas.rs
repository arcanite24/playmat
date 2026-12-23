//! Mercadian Atlas: "At the beginning of your end step, if you didn't play a land this turn, you may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MercadianAtlas.MercadianAtlasCondition", no_land_played)];

fn no_land_played(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).lands_played == 0
}
