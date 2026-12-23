//! `PhyrexianTotemCondition`: the source permanent (or its battlefield LKI) is a creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("PhyrexianTotemCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone == Zone::Battlefield {
        game.has_type(source, CardType::Creature)
    } else if let Some(lki) = &o.lki_def {
        lki.types.contains(&CardType::Creature)
    } else {
        false
    }
}
