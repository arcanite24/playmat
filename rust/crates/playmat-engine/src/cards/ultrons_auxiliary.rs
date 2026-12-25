//! Ultron's Auxiliary: "Whenever another artifact is put into your graveyard from the battlefield or an artifact card
//! is put into your graveyard from anywhere other than the battlefield, put a +1/+1 counter on this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "UltronsAuxiliary.UltronsAuxiliaryTriggeredAbility",
    "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), false, StaticFilters.FILTER_CARD_ARTIFACT, TargetController.YOU, SetTargetPointer.CARD)",
    not_self,
)];

/// Matches another artifact dying from the battlefield or any artifact card entering your graveyard from elsewhere.
fn not_self(game: &Game, item: &StackItem) -> bool {
    let Some(card) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(o),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let zcc = game.obj(card).zcc;
    match game.watch.to_graveyard.iter().rev().find(|&&(id, z, _)| id == card && z == zcc) {
        Some(&(_, _, true)) => card != item.card,
        _ => true,
    }
}
