//! Savaen Elves: "{G}{G}, {T}: Destroy target Aura attached to a land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("SavaenElves.SavaenElvesPredicate", attached_to_land)];

/// Matches permanents attached to a land permanent.
fn attached_to_land(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(attached_to) = game.attached(id) else {
        return false;
    };
    game.obj(attached_to).zone == Zone::Battlefield && game.has_type(attached_to, CardType::Land)
}
