//! Boneyard Scourge: "Flying. Whenever a Dragon you control dies while Boneyard Scourge is in your graveyard, you may
//! pay {1}{B}. If you do, return Boneyard Scourge from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BoneyardScourge.DiesWhileInGraveyardTriggeredAbility",
    "new DiesCreatureTriggeredAbility(Zone.GRAVEYARD, new DoIfCostPaid(new ReturnSourceFromGraveyardToBattlefieldEffect(), new ManaCostsImpl<>(\"{1}{B}\")), false, new FilterControlledPermanent(SubType.DRAGON, \"a Dragon you control\"), false)",
    any_batch,
)];
