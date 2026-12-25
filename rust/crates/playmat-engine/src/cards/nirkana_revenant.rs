//! Nirkana Revenant: "Whenever you tap a Swamp for mana, add an additional {B}.
//! {B}: Nirkana Revenant gets +1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NirkanaRevenant.NirkanaRevenantTriggeredAbility",
    "new TapForManaAllTriggeredAbility(new BasicManaEffect(Mana.BlackMana(1)), StaticFilters.FILTER_LAND, SetTargetPointer.PERMANENT)",
    is_your_swamp,
)];

/// Only triggers when you tap a Swamp you control for mana.
fn is_your_swamp(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(land)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let o = game.obj(land);
    o.controller == item.controller && game.has_subtype(land, "Swamp")
}
