//! Disa the Restless: "Whenever a Lhurgoyf permanent card is put into your graveyard from anywhere other than the
//! battlefield, put it onto the battlefield. Whenever one or more creatures you control deal combat damage to a player,
//! create a Tarmogoyf token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DisaTheRestless.DisaTheRestlessTriggeredAbility",
    "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new ReturnFromGraveyardToBattlefieldTargetEffect().setText(\"put it onto the battlefield\"), false, filter, TargetController.YOU, SetTargetPointer.CARD)",
    not_from_battlefield,
)];

/// `checkTrigger`: `((ZoneChangeEvent) event).getFromZone() != Zone.BATTLEFIELD`
fn not_from_battlefield(game: &Game, item: &StackItem) -> bool {
    let Some(card) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(o),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let zcc = game.obj(card).zcc;
    match game.watch.to_graveyard.iter().rev().find(|&&(id, z, _)| id == card && z == zcc) {
        Some(&(_, _, from_bf)) => !from_bf,
        None => true,
    }
}
