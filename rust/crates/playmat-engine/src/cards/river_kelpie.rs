//! River Kelpie: "Whenever River Kelpie or another permanent enters from a graveyard, draw a card. Whenever a player
//! casts a spell from a graveyard, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RiverKelpie.RiverKelpieTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_PERMANENT)",
        entered_from_graveyard,
    ),
    Handler::trigger(
        "RiverKelpie.RiverKelpieTriggeredAbility2",
        "new SpellCastAllTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
        cast_from_graveyard,
    ),
];

fn entered_from_graveyard(game: &Game, item: &StackItem) -> bool {
    item.entering.iter().any(|&o| game.obj(o).entered_from == Some(Zone::Graveyard))
}

fn cast_from_graveyard(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    game.obj(spell).cast_from == Some(Zone::Graveyard)
}
