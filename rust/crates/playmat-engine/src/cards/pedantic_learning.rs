//! Pedantic Learning: "Whenever a land card is put into your graveyard from your library, you may pay {1}. If you do,
//! draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PedanticLearning.PedanticLearningTriggeredAbility",
    "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new DoIfCostPaid(new DrawCardSourceControllerEffect(1), new ManaCostsImpl<>(\"{1}\")), false, StaticFilters.FILTER_CARD_LAND, TargetController.YOU, SetTargetPointer.CARD)",
    from_library,
)];

fn from_library(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(Target::Obj(card)) = item.targets.iter().flatten().find_map(|t| match *t {
        Target::Obj(o) => Some(Target::Obj(o)),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    let zcc = game.obj(card).zcc;
    let from_bf = game
        .watch
        .to_graveyard
        .iter()
        .rev()
        .find(|&&(id, z, _)| id == card && z == zcc)
        .is_some_and(|&(_, _, bf)| bf);
    if from_bf || game.discarded_this_turn.contains(&(card, zcc)) {
        return false;
    }
    if game.watch.spells.iter().any(|s| s.card == card) {
        return false;
    }
    let owner = game.obj(card).owner;
    game.watch.library_to_graveyard.contains(&owner)
}
