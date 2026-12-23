//! Old Man Willow: "Whenever Old Man Willow attacks, you may sacrifice another creature or a token. When you
//! do, target creature an opponent controls gets -2/-2 until end of turn." (`OldManWillowPredicate`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "OldManWillow.OldManWillowPredicate",
    another_creature_or_token,
)];

fn another_creature_or_token(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).token {
        return true;
    }
    Some(id) != source && game.has_type(id, CardType::Creature)
}
