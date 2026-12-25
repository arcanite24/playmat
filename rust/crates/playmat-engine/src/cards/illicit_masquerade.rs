//! Illicit Masquerade: "Whenever a creature you control with an impostor counter on it dies, exile it. Return up to
//! one other target creature card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "IllicitMasquerade.IllicitMasquerageAbility",
        "new DiesCreatureTriggeredAbility(new ExileTargetEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE, true)",
        has_impostor_counter,
    ),
    Handler::predicate("IllicitMasquerade.IllicitMasqueradePredicate", not_triggering_card),
];

fn has_impostor_counter(game: &Game, item: &StackItem) -> bool {
    let Some((died, _)) = item.died else {
        return false;
    };
    game.watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == died)
        .is_some_and(|l| l.counters.iter().any(|(name, n)| name == "impostor" && *n > 0))
}

fn not_triggering_card(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let died = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.died.map(|(d, _)| d))
        .or_else(|| game.stack.last().and_then(|item| item.died.map(|(d, _)| d)));
    died != Some(id)
}
