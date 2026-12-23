//! Jason Bright, Glowing Prophet: "Whenever a Zombie or Mutant you control dies, if its power was different from
//! its base power, draw a card. Come Fly With Me -- {2}, Sacrifice a creature: Put a +1/+1 counter on target creature
//! you control. It gains flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("JasonBrightGlowingProphet.JasonBrightGlowingProphetPredicate", pred)];

fn pred(game: &Game, _you: Seat, _src: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield {
        game.power_toughness(id).0 != o.def.power
    } else {
        o.power_lki.unwrap_or(o.def.power) != o.def.power
    }
}
