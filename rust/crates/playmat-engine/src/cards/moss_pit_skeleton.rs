//! Moss-Pit Skeleton: "Kicker {3}. If Moss-Pit Skeleton was kicked, it enters with three +1/+1 counters on it.
//! Whenever one or more +1/+1 counters are put on a creature you control, if Moss-Pit Skeleton is in your graveyard,
//! you may put Moss-Pit Skeleton on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MossPitSkeleton.MossPitSkeletonTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(Zone.GRAVEYARD, new PutOnLibrarySourceEffect(true), CounterType.P1P1, StaticFilters.FILTER_CONTROLLED_CREATURE, TargetController.ANY, false, true)",
    in_graveyard,
)];

/// `SourceInGraveyardCondition`: this card is still the same object in its owner's graveyard both when the ability
/// triggers and when it resolves.
fn in_graveyard(game: &Game, item: &StackItem) -> bool {
    let o = game.obj(item.card);
    o.zone == Zone::Graveyard && item.ability.is_some_and(|(_, zcc)| o.zcc == zcc)
}
