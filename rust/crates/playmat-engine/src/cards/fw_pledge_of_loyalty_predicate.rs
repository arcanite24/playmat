//! `PledgeOfLoyaltyPredicate`: shares a color with a permanent you control.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("PledgeOfLoyaltyPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let colors = game.colors(id);
    if colors.is_empty() {
        return false;
    }
    game.battlefield.iter().any(|&oid| {
        game.obj(oid).controller == you && game.colors(oid).iter().any(|c| colors.contains(c))
    })
}
