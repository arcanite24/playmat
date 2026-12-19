//! Mobilizer Mech: "Flying. Whenever Mobilizer Mech becomes crewed, up to one other target Vehicle you control becomes
//! an artifact creature until end of turn. Crew 3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MobilizerMech.MobilizerMechTriggeredAbility",
    "new BecomesCrewedTriggeredAbility(new AddCardTypeTargetEffect(Duration.EndOfTurn, CardType.ARTIFACT, CardType.CREATURE))",
    any_batch,
)];
