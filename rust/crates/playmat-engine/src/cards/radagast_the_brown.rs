//! Radagast the Brown: "Whenever Radagast the Brown or another nontoken creature you control enters, look at the
//! top X cards of your library, where X is that creature's mana value. You may reveal a creature card from among them
//! that doesn't share a creature type with a creature you control and put it into your hand. Put the rest on the
//! bottom of your library in a random order."

use super::invasion_of_new_capenna::share_creature_types;
use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("RadagastTheBrown.RadagastTheBrownPredicate", no_shared_creature_type)];

fn no_shared_creature_type(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let owner = game.obj(id).owner;
    !game.battlefield.iter().any(|&o| {
        let ob = game.obj(o);
        ob.controller == owner
            && !ob.phased_out
            && game.has_type(o, CardType::Creature)
            && share_creature_types(game, id, o)
    })
}
