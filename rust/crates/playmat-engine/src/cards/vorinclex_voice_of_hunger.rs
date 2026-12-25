//! Vorinclex, Voice of Hunger: "Trample. Whenever you tap a land for mana, add one mana of any type that land
//! produced. Whenever an opponent taps a land for mana, that land doesn't untap during its controller's next untap
//! step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VorinclexVoiceOfHunger.VorinclexTriggeredAbility2",
    "new TapForManaAllTriggeredAbility(new DontUntapInControllersNextUntapStepTargetEffect(), StaticFilters.FILTER_LAND, SetTargetPointer.PERMANENT)",
    is_opponents_land,
)];

/// Only triggers when an opponent taps a land for mana.
fn is_opponents_land(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(land)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let o = game.obj(land);
    o.controller != item.controller && game.has_type(land, CardType::Land)
}
