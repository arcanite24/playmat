//! Decaying Soil: "Threshold - As long as seven or more cards are in your graveyard, Decaying Soil has 'Whenever a
//! nontoken creature is put into your graveyard from the battlefield, you may pay {1}. If you do, return that card
//! to your hand.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DecayingSoil.DecayingSoilTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new DoIfCostPaid(new ReturnFromGraveyardToHandTargetEffect(), new GenericManaCost(1)), false, StaticFilters.FILTER_PERMANENT_CREATURE, true)",
    check,
)];

fn check(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(dying)) = item.targets.first().and_then(|g| g.first()) else {
        return false;
    };
    let o = game.obj(*dying);
    o.owner == item.controller && !o.token
}
