//! Reunion of the House: "Return any number of target creature cards with total power 10 or less from your
//! graveyard to the battlefield. Exile Reunion of the House." (`ReunionOfTheHouseTarget`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "ReunionOfTheHouse.ReunionOfTheHouseTarget",
    "new TargetCardInYourGraveyard(0, Integer.MAX_VALUE, StaticFilters.FILTER_CARD_CREATURES_YOUR_GRAVEYARD)",
    total_power_at_most_10,
)];

fn total_power_at_most_10(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let used: i32 = game
        .chosen_before
        .iter()
        .filter_map(|t| if let Target::Obj(o) = *t { Some(game.obj(o).def.power) } else { None })
        .sum();
    used + game.obj(id).def.power <= 10
}
