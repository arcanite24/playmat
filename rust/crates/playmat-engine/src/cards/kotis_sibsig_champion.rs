//! Kotis, Sibsig Champion: "Once during each of your turns, you may cast a creature spell from your graveyard by
//! exiling three other cards from your graveyard in addition to paying its other costs. Whenever one or more
//! creatures you control enter, if one or more of them entered from a graveyard or was cast from a graveyard, put
//! two +1/+1 counters on Kotis."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "KotisSibsigChampion.KotisSibsigTriggeredAbility",
    "new ZoneChangeBatchTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(2)), null, Zone.BATTLEFIELD, StaticFilters.FILTER_OTHER_CONTROLLED_CREATURES, TargetController.YOU, false)",
    entered_or_cast_from_graveyard,
)];

fn entered_or_cast_from_graveyard(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    item.batch.iter().any(|&(id, _zcc, from)| {
        from == Zone::Graveyard
            || (from == Zone::Stack
                && game
                    .watch
                    .spells
                    .iter()
                    .rev()
                    .any(|s| s.card == id && s.from == Some(Zone::Graveyard)))
    })
}
