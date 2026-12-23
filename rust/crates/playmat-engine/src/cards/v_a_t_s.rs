//! V.A.T.S.: "Split second. Choose any number of target creatures with equal toughness. Destroy the chosen creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "VATS.VATSTarget",
    "new TargetPermanent(0, Integer.MAX_VALUE, StaticFilters.FILTER_PERMANENT_CREATURE, false)",
    can_target,
)];

/// `canTarget`: must share toughness with the first chosen creature, if any.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(first) = game.chosen_before.iter().find_map(|t| match t {
        Target::Obj(o) if *o != id => Some(*o),
        _ => None,
    }) else {
        return true;
    };
    game.power_toughness(first).1 == game.power_toughness(id).1
}
