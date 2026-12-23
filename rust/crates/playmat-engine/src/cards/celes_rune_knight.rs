//! Celes, Rune Knight: "Whenever one or more other creatures you control enter, if one or more of them entered from
//! a graveyard or was cast from a graveyard, put a +1/+1 counter on each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CelesRuneKnight.CelesRuneKnightTriggeredAbility",
    "new EntersBattlefieldOneOrMoreTriggeredAbility(new AddCountersAllEffect(CounterType.P1P1.createInstance(), StaticFilters.FILTER_CONTROLLED_CREATURE), StaticFilters.FILTER_OTHER_CONTROLLED_CREATURES, TargetController.YOU)",
    check,
)];

fn from_or_cast_from_graveyard(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.entered_from == Some(Zone::Graveyard)
        || (o.entered_from == Some(Zone::Stack) && o.cast_from == Some(Zone::Graveyard))
}

fn check(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if let Some(id) = item.entering {
        if id != item.card && from_or_cast_from_graveyard(game, id) {
            return true;
        }
    }
    if let Some(group) = item.targets.first() {
        for t in group {
            if let Target::Obj(id) = t {
                if *id != item.card && from_or_cast_from_graveyard(game, *id) {
                    return true;
                }
            }
        }
    }
    game.entering_together.iter().any(|&id| {
        id != item.card
            && game.obj(id).controller == item.controller
            && game.has_type(id, CardType::Creature)
            && from_or_cast_from_graveyard(game, id)
    })
}
