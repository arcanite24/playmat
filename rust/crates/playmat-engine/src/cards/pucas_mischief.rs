//! Puca's Mischief: "At the beginning of your upkeep, you may exchange control of target nonland permanent you
//! control and target nonland permanent an opponent controls with an equal or lesser mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "PucasMischief.PucasMischiefSecondTarget",
    "new TargetPermanent(StaticFilters.FILTER_OPPONENTS_PERMANENT_NON_LAND)",
    can_target,
)];

/// Matches a permanent an opponent controls with mana value less than or equal to the first target's mana value.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(first) = game.chosen_before.iter().find_map(|t| match t {
        Target::Obj(o) => Some(*o),
        _ => None,
    }) else {
        return true;
    };
    first != id && game.obj(id).def.mana_value() <= game.obj(first).def.mana_value()
}
