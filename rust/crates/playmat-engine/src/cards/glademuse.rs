//! Glademuse: "Whenever a player casts a spell, if it's not their turn, that player draws a card."
//! (`GlademusePredicate`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("Glademuse.GlademusePredicate", not_their_turn)];

fn not_their_turn(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game
        .stack
        .iter()
        .find(|s| s.card == id && s.ability.is_none())
        .map_or_else(|| game.obj(id).controller, |s| s.controller);
    game.active != Some(ctrl)
}
