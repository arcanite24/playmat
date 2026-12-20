//! Shard of the Void Dragon: "Flying. Whenever Shard of the Void Dragon attacks, each opponent sacrifices a nonland
//! permanent. Whenever an artifact is put into a graveyard from the battlefield or is put into exile from the
//! battlefield, put two +1/+1 counters on Shard of the Void Dragon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ShardOfTheVoidDragon.ShardOfTheVoidDragonTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(2)), StaticFilters.FILTER_PERMANENT_ARTIFACT)",
    to_graveyard_or_exile,
)];

/// `ZONE_CHANGE` from battlefield to graveyard or exile. Checked only as it triggers so moving the artifact card later
/// before resolution does not cancel the counters.
fn to_graveyard_or_exile(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.left.is_some_and(|o| matches!(game.obj(o).zone, Zone::Graveyard | Zone::Exile))
}
