//! Return from Extinction: "Choose one -- Return target creature card from your graveyard to your hand. Or return
//! two target creature cards that share a creature type from your graveyard to your hand."

use super::*;
use super::invasion_of_new_capenna::share_creature_types;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "ReturnFromExtinction.ReturnFromExtinctionTarget",
    "new TargetCardInYourGraveyard(2, 2, StaticFilters.FILTER_CARD_CREATURE, false)",
    shares_type_with_chosen,
)];

/// `canTarget`: shares a creature type with the first card already chosen (if any).
fn shares_type_with_chosen(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(first) = game.chosen_before.iter().find_map(|t| match *t {
        Target::Obj(o) if o != id => Some(o),
        _ => None,
    }) else {
        return true;
    };
    share_creature_types(game, first, id)
}
