//! Dreadhound: "When Dreadhound enters, mill three cards. Whenever a creature dies or a creature card is put into a
//! graveyard from a library, each opponent loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Dreadhound.DreadhoundTriggeredAbility",
    "new PutCardIntoGraveFromAnywhereAllTriggeredAbility(new LoseLifeOpponentsEffect(1), false, StaticFilters.FILTER_CARD_CREATURE, TargetController.ANY, SetTargetPointer.CARD)",
    dies_or_from_library,
)];

fn dies_or_from_library(game: &Game, item: &StackItem) -> bool {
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
    if from_bf {
        return true;
    }
    if game.discarded_this_turn.contains(&(card, zcc)) {
        return false;
    }
    if game.watch.spells.iter().any(|s| s.card == card) {
        return false;
    }
    let owner = game.obj(card).owner;
    game.watch.library_to_graveyard.contains(&owner)
}
