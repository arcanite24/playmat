//! Molder Beast: "Trample. Whenever an artifact is put into a graveyard from the battlefield, Molder Beast gets +2/+0
//! until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MolderBeast.MolderBeastTriggeredAbility",
    "new PutIntoGraveFromBattlefieldAllTriggeredAbility(new BoostSourceEffect(2, 0, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_ARTIFACT, false)",
    any_batch,
)];
